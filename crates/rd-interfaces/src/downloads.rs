//! The `downloads` interface: files fetched from the web into the shared `Download` folder,
//! carried on whether or not the application that asked is running.

use super::*;

pub const NAME: &str = "rustdroid.downloads";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum State {
    /// For its turn, for the network, or to try again.
    Waiting,
    Running,
    Done,
    /// Why, in words.
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Download {
    pub id: u32,
    pub url: String,
    /// The file's name in the `Download` folder. It may change when done, to replace nothing.
    pub name: String,
    /// Bytes there are, and how many there will be if the server said.
    pub done: u64,
    pub size: Option<u64>,
    pub state: State,
}

methods!("rustdroid.downloads" version 1 {
    // Fetches an address into a file of this name, or one taken from the address if it is
    // empty. For applications that may use the network. Returns the download's number.
    Enqueue = 0 ((String, String)) -> u32;
    // The caller's own, oldest first; all of them for the system.
    List = 1 (()) -> Vec<Download>;
    // Stops one and removes what there is of it, or forgets a finished one, keeping the file.
    Cancel = 2 (u32) -> ();
    // A number that differs after every change. Subscribed to.
    Watch = 3 (()) -> u64;
});
