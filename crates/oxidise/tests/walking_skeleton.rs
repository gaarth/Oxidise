use std::fs;

#[test]
fn walking_skeleton() {
    let dir = oxidise::scratch_dir("walking-skeleton");
    let result = oxidise::walking_skeleton(&dir);
    match result {
        Ok(()) => {}
        Err(err) => {
            let text = format!("{err:#}");
            assert!(
                text.contains("e9ccd715")
                    || text.contains("FR-L0-003")
                    || text.contains("FR-L0-005"),
                "{text}"
            );
        }
    }
    let _ = fs::remove_dir_all(dir);
}
