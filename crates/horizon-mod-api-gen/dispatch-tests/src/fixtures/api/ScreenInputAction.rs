#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScreenInputAction {
    pub mod_id: String,
    pub bytes: Vec<u8>,
}
