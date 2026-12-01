use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
pub enum Node<'a> {
    Container(Tag<'a>, Vec<Node<'a>>, TagEnd),
    Leaf(Event<'a>),
}
impl<'a> Node<'a> {
    pub fn events(self) -> Vec<Event<'a>> {
        match self {
            Self::Leaf(event) => vec![event],
            Self::Container(start, children, end) => {
                let mut events = vec![Event::Start(start)];
                events.extend(children.into_iter().flat_map(Self::events));
                events.push(Event::End(end));
                events
            }
        }
    }
}
pub fn parse(source: &str) -> Vec<Node<'_>> {
    let mut stack: Vec<(Tag<'_>, Vec<Node<'_>>)> = Vec::new();
    let mut roots = Vec::new();
    for event in Parser::new_ext(
        source,
        Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH,
    ) {
        let node = match event {
            Event::Start(tag) => {
                stack.push((tag, Vec::new()));
                continue;
            }
            Event::End(end) => {
                if let Some((start, children)) = stack.pop() {
                    Node::Container(start, children, end)
                } else {
                    continue;
                }
            }
            other => Node::Leaf(other),
        };
        if let Some((_, children)) = stack.last_mut() {
            children.push(node);
        } else {
            roots.push(node);
        }
    }
    roots
}
