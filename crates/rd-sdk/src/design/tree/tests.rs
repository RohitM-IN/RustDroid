use super::*;

#[test]
fn walks_each_node_before_its_children() {
    let mut tree = Tree::<()>::new();
    let above = tree.open();
    tree.push(Block::Text("a".into()));
    tree.push(Block::Text("b".into()));
    tree.close(Group::Row, above);
    tree.push(Block::Text("c".into()));
    let said: Vec<_> = tree
        .walk()
        .map(|node| match &node.block {
            Block::Header(text) | Block::Text(text) => text.as_str(),
            _ => "",
        })
        .collect();
    assert_eq!(said, ["", "a", "b", "c"]);
}

#[test]
fn a_node_keeps_its_name_when_another_kind_comes_in_above() {
    let mut before = Tree::<()>::new();
    before.push(Block::Text("kept".into()));
    let mut after = Tree::<()>::new();
    after.push(Block::Spinner);
    after.push(Block::Text("kept".into()));
    let id = before.get(0).map(|node| node.id);
    assert_eq!(id, after.get(1).map(|node| node.id));
}
