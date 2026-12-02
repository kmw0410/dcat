use pulldown_cmark::{Event, Options, Parser, Tag};
#[derive(Clone)]
pub enum Node<'a> {
    Container(Tag<'a>, Vec<Node<'a>>),
    Leaf(Event<'a>),
}
pub fn parse(source: &str) -> impl Iterator<Item = Node<'_>> {
    let mut stack: Vec<(Tag<'_>, Vec<Node<'_>>)> = Vec::new();
    let mut parser = Parser::new_ext(
        source,
        Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS,
    );
    std::iter::from_fn(move || {
        for event in parser.by_ref() {
            let node = match event {
                Event::Start(tag) => {
                    stack.push((tag, Vec::new()));
                    continue;
                }
                Event::End(_) => {
                    if let Some((start, children)) = stack.pop() {
                        Node::Container(start, children)
                    } else {
                        continue;
                    }
                }
                other => Node::Leaf(other),
            };
            if let Some((_, children)) = stack.last_mut() {
                children.push(node);
            } else {
                return Some(node);
            }
        }
        None
    })
}
