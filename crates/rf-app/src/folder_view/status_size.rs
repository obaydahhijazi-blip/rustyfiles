//! An independent, cancellable measurement of just the current status-bar target.
use super::*;
use rf_win::foldersize::SizeBatch;

#[derive(Default)]
pub(super) struct StatusSize {
    key: Option<sel_duration::SelectionKey>,
    pub(super) label: Option<String>,
    task: Option<gpui_kit::Task<()>>,
    batch: Option<Arc<SizeBatch>>,
}

impl Drop for StatusSize {
    fn drop(&mut self) {
        if let Some(b) = &self.batch { b.cancel(); }
    }
}

fn total_bytes(files: u64, batch: &SizeBatch) -> u64 {
    (0..batch.len()).fold(files, |n, i| n.saturating_add(batch.totals(i).bytes))
}

impl FolderView {
    pub(crate) fn status_size_text(&mut self, enabled: bool, cx: &mut Context<Self>) -> Option<String> {
        if !enabled || self.loading || self.marquee.is_some() {
            self.status_size = Default::default();
            return None;
        }
        if self.selected.is_empty() {
            self.status_size = Default::default();
            let (vi,i) = self.status_hover?;
            if self.visible.get(vi) != Some(&i) { return None; }
            return self.hover_size_text(&self.path_of(i)?, cx);
        }
        let key = sel_duration::selection_key(self.generation, self.entries_gen, &self.selected, false);
        if self.status_size.key == Some(key) { return self.status_size.label.clone(); }
        self.status_size = Default::default();
        self.status_size.key = Some(key);
        let mut files = 0u64;
        let mut dirs = Vec::new();
        for i in self.selected.iter().copied() {
            let e = self.entries.get(i as usize)?;
            if !e.is_dir() {
                files = files.saturating_add(e.size);
                continue;
            }
            if e.is_symlink() || e.is_cloud_placeholder() || !self.props_local() { return None; }
            dirs.push(self.path_of(i)?);
        }
        if dirs.is_empty() { return None; }
        let pending = if crate::i18n::arabic_ui() { "جارٍ حساب الحجم…" } else { "…" };
        self.status_size.label = Some(pending.to_owned());
        self.status_size.task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(std::time::Duration::from_millis(120)).await;
            let batch = SizeBatch::start(dirs);
            if !this.update(cx, |v, _| {
                if v.status_size.key != Some(key) { return false; }
                v.status_size.batch = Some(batch.clone());
                true
            }).unwrap_or(false) { batch.cancel(); return; }
            loop {
                cx.background_executor().timer(std::time::Duration::from_millis(80)).await;
                let done = batch.finished();
                let n = total_bytes(files, &batch);
                let label = if done { format::size(n) } else if n == 0 { pending.to_owned() } else { format!("{}…", format::size(n)) };
                if !this.update(cx, |v, cx| {
                    if v.status_size.key != Some(key) { return false; }
                    if v.status_size.label.as_ref() != Some(&label) {
                        v.status_size.label = Some(label);
                        cx.notify();
                    }
                    if done { v.status_size.batch = None; }
                    !done
                }).unwrap_or(false) { break; }
            }
        }));
        self.status_size.label.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::{SizeBatch, total_bytes};
    #[test]
    fn folders_and_files_include_nested_and_empty() {
        let tmp = std::env::temp_dir().join(format!("rf-status-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&tmp).unwrap();
        let dirs: Vec<_> = ["بيانات", "ثان", "فارغ"].map(|s| tmp.join(s)).to_vec();
        for d in &dirs { std::fs::create_dir(d).unwrap(); }
        let nested = dirs[0].join("sub");
        std::fs::create_dir(&nested).unwrap();
        std::fs::write(nested.join("one"), [0; 1024]).unwrap();
        std::fs::write(dirs[1].join("two"), [0; 2048]).unwrap();
        let b = SizeBatch::start(dirs);
        for _ in 0..500 {
            if b.finished() { break; }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(b.finished());
        assert_eq!(b.totals(2).bytes, 0);
        assert_eq!(total_bytes(512, &b), 3584);
        std::fs::remove_dir_all(tmp).unwrap();
    }
}
