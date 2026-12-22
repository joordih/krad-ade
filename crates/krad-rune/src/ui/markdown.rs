mod blocks;
mod inline;
mod live;
mod table;
mod view;

pub(crate) use blocks::{blocks, Block};
pub(crate) use inline::{is_url, link, link_ink, Inline};
pub(crate) use live::settled;
pub(crate) use view::{body, open_url, with_links, Arrival, Copied, Look};
