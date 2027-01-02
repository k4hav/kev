//! Pages saved for offline reading, with a small full-text search.
//! Each page is two files: `<id>.mhtml` (the page) and `<id>.txt` (its text).

use crate::store::Store;
use std::{fs, io, path::PathBuf, time::SystemTime};

/// Linux saves the whole page in one MHTML file; elsewhere it is the page's HTML.
const KIND: &str = if cfg!(target_os = "linux") {
    "mhtml"
} else {
    "html"
};

#[derive(Clone)]
pub struct Saved {
    pub id: String,
    pub url: String,
    pub title: String,
}

impl Store {
    fn offline_dir(&self) -> PathBuf {
        self.data_dir().join("offline")
    }

    /// Newest first.
    pub fn saved_pages(&self) -> Vec<Saved> {
        let index = fs::read_to_string(self.offline_dir().join("index.tsv")).unwrap_or_default();
        index
            .lines()
            .filter_map(|line| {
                let mut parts = line.splitn(3, '\t');
                Some(Saved {
                    id: parts.next()?.into(),
                    url: parts.next()?.into(),
                    title: parts.next()?.into(),
                })
            })
            .collect()
    }

    fn write_index(&self, pages: &[Saved]) -> io::Result<()> {
        let clean = |text: &str| text.replace(['\t', '\n', '\r'], " ");
        let text: String = pages
            .iter()
            .map(|p| format!("{}\t{}\t{}\n", p.id, clean(&p.url), clean(&p.title)))
            .collect();
        fs::write(self.offline_dir().join("index.tsv"), text)
    }

    /// The id to save `url` under, and the file for the page itself.
    pub fn new_saved_file(&self, url: &str) -> io::Result<(String, PathBuf)> {
        fs::create_dir_all(self.offline_dir())?;
        let id = match self.saved_for(url) {
            Some(page) => page.id,
            None => SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .map_err(io::Error::other)?
                .as_millis()
                .to_string(),
        };
        let file = self.offline_dir().join(format!("{id}.{KIND}"));
        Ok((id, file))
    }

    /// Lists the page once its file has been written.
    pub fn add_saved(&self, id: &str, url: &str, title: &str, text: &str) -> io::Result<()> {
        fs::write(self.offline_dir().join(format!("{id}.txt")), text)?;
        let mut pages = self.saved_pages();
        pages.retain(|p| p.url != url);
        pages.insert(
            0,
            Saved {
                id: id.into(),
                url: url.into(),
                title: title.into(),
            },
        );
        self.write_index(&pages)
    }

    pub fn saved_for(&self, url: &str) -> Option<Saved> {
        self.saved_pages().into_iter().find(|p| p.url == url)
    }

    /// The file of a listed page. Unknown ids give nothing.
    pub fn saved_file(&self, id: &str) -> Option<PathBuf> {
        let known = self.saved_pages().iter().any(|p| p.id == id);
        known.then(|| self.offline_dir().join(format!("{id}.{KIND}")))
    }

    pub fn remove_saved(&self, id: &str) {
        if self.saved_file(id).is_none() {
            return;
        }
        for kind in [KIND, "txt"] {
            let _ = fs::remove_file(self.offline_dir().join(format!("{id}.{kind}")));
        }
        let mut pages = self.saved_pages();
        pages.retain(|p| p.id != id);
        if let Err(error) = self.write_index(&pages) {
            eprintln!("kev: cannot update offline pages: {error}");
        }
    }

    /// Pages whose title, address or text contain every word of `query`.
    pub fn search_saved(&self, query: &str) -> Vec<Saved> {
        let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
        let mut pages = self.saved_pages();
        pages.retain(|page| {
            let text = fs::read_to_string(self.offline_dir().join(format!("{}.txt", page.id)));
            let all =
                format!("{} {} {}", page.title, page.url, text.unwrap_or_default()).to_lowercase();
            words.iter().all(|word| all.contains(word))
        });
        pages
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_search_and_remove() {
        let dir = std::env::temp_dir().join(format!("kev-offline-{}", std::process::id()));
        let store = Store::new(dir.clone(), dir.clone());
        let (id, _) = store.new_saved_file("https://a.com").unwrap();
        store
            .add_saved(&id, "https://a.com", "Rust book", "Ownership and Borrowing")
            .unwrap();
        assert_eq!(store.search_saved("rust borrowing").len(), 1);
        assert!(store.search_saved("python").is_empty());
        assert!(store.saved_file("../x").is_none());
        store.remove_saved(&id);
        assert!(store.saved_pages().is_empty());
        let _ = fs::remove_dir_all(dir);
    }
}
