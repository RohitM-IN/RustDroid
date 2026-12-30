use super::*;
use crate::design::{Label, TextStyle};

fn text(text: &str) -> Block<()> {
    Block::Label(Label {
        text: text.into(),
        style: TextStyle::Body,
        muted: false,
        step: Some(24),
        inset: 4,
    })
}

#[test]
fn walks_each_node_before_its_children() {
    let mut tree = Tree::<()>::new();
    let above = tree.open();
    tree.push(text("a"));
    tree.push(text("b"));
    tree.close(Group::Row, above);
    tree.push(text("c"));
    let said: Vec<_> = tree
        .walk()
        .map(|node| match &node.block {
            Block::Label(label) => label.text.as_str(),
            _ => "",
        })
        .collect();
    assert_eq!(said, ["", "a", "b", "c"]);
}

#[test]
fn a_node_keeps_its_name_when_another_kind_comes_in_above() {
    let mut before = Tree::<()>::new();
    before.push(text("kept"));
    let mut after = Tree::<()>::new();
    after.push(Block::Spinner);
    after.push(text("kept"));
    let id = before.get(0).map(|node| node.id);
    assert_eq!(id, after.get(1).map(|node| node.id));
}
