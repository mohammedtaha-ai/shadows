use super::app;
use shadows_core::{NativeProfiles, testing::fake_acp_path};

pub async fn fixture(mode: &str) -> app::App {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    std::fs::write(dir.join("scenario"), mode).unwrap();
    let profiles = NativeProfiles::new(fake_acp_path(), None).with_claude_home(dir.to_owned());
    app::test_app_with_native(dir, profiles).await.owning(tmp)
}
