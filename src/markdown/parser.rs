use pulldown_cmark::{Event, Options, Parser, Tag};
#[derive(Clone)]
pub enum Node<'a> {
    Container(Tag<'a>, Vec<Node<'a>>),
    Leaf(Event<'a>),
}

pub fn task_prefix(text: &str) -> Option<(bool, &str)> {
    let (checked, rest) = if let Some(rest) = text.strip_prefix("[ ]") {
        (false, rest)
    } else {
        let rest = text
            .strip_prefix("[V]")
            .or_else(|| text.strip_prefix("[v]"))
            .or_else(|| text.strip_prefix("[x]"))
            .or_else(|| text.strip_prefix("[X]"))?;
        (true, rest)
    };
    if !rest.is_empty() && !rest.starts_with([' ', '\t']) {
        return None;
    }
    Some((checked, rest.trim_start_matches([' ', '\t'])))
}

pub fn replace_task_prefix(nodes: &mut Vec<Node<'_>>) -> bool {
    let Some(Node::Leaf(Event::Text(first))) = nodes.first() else {
        return false;
    };
    if !first.starts_with('[') {
        return false;
    }
    let mut text = String::new();
    let mut count = 0;
    for node in nodes.iter() {
        if let Node::Leaf(Event::Text(part)) = node {
            text.push_str(part);
            count += 1;
        } else {
            break;
        }
    }
    let Some((checked, rest)) = task_prefix(&text) else {
        return false;
    };
    let rest = rest.to_owned();
    nodes.splice(..count, [Node::Leaf(Event::TaskListMarker(checked))]);
    if !rest.is_empty() {
        nodes.insert(1, Node::Leaf(Event::Text(rest.into())));
    }
    true
}

fn normalize_item(nodes: &mut Vec<Node<'_>>) {
    if let Some(Node::Container(Tag::Paragraph, children)) = nodes.first_mut() {
        replace_task_prefix(children);
    } else {
        replace_task_prefix(nodes);
    }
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
                    if let Some((start, mut children)) = stack.pop() {
                        if matches!(start, Tag::Item) {
                            normalize_item(&mut children);
                        }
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
