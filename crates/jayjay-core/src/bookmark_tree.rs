use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug)]
pub struct BookmarkTreeRow {
    pub name: String,
    pub path: String,
    pub depth: u32,
    pub bookmark_index: Option<u32>,
    pub count: u32,
    pub expanded: bool,
}

struct Group<'a> {
    path: &'a str,
    name: &'a str,
    depth: u32,
    indices: Vec<usize>,
}

/// Names arrive in display order after filtering. Only expanded prefixes need their children built.
pub fn rows(
    names: &[impl AsRef<str>],
    toggled: &HashSet<String>,
    searching: bool,
) -> Vec<BookmarkTreeRow> {
    let mut rows = Vec::new();
    let mut pending = vec![Group {
        path: "",
        name: "",
        depth: 0,
        indices: (0..names.len()).collect(),
    }];
    while let Some(group) = pending.pop() {
        let (depth, offset) = if group.path.is_empty() {
            (0, 0)
        } else {
            let expanded = searching ^ toggled.contains(group.path);
            rows.push(BookmarkTreeRow {
                name: group.name.to_owned(),
                path: group.path.to_owned(),
                depth: group.depth,
                bookmark_index: None,
                count: group.indices.len() as u32,
                expanded,
            });
            if !expanded {
                continue;
            }
            (group.depth + 1, group.path.len() + 1)
        };
        let mut groups = HashMap::new();
        let mut children = Vec::<Group>::new();
        for index in group.indices {
            let full = names[index].as_ref();
            let name = &full[offset..];
            if let Some((part, rest)) = name.split_once('/')
                && !part.is_empty()
                && !rest.is_empty()
                && !rest.starts_with('/')
            {
                let path = &full[..offset + part.len()];
                let position = groups.entry(path).or_insert_with(|| {
                    children.push(Group {
                        path,
                        name: part,
                        depth,
                        indices: Vec::new(),
                    });
                    children.len() - 1
                });
                children[*position].indices.push(index);
            } else {
                rows.push(BookmarkTreeRow {
                    name: name.to_owned(),
                    path: full.to_owned(),
                    depth,
                    bookmark_index: Some(index as u32),
                    count: 0,
                    expanded: false,
                });
            }
        }
        pending.extend(children.into_iter().rev());
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::rows;
    use std::collections::HashSet;

    #[test]
    fn nested_groups_count_descendants_and_keep_full_bookmark_identity() {
        let names = [
            "feature",
            "feature/auth/login",
            "feature/auth/logout",
            "feature/search",
            "fix/caret",
        ]
        .map(String::from);
        let closed = rows(&names, &HashSet::new(), false);
        assert_eq!(closed.len(), 3);
        assert_eq!(closed[0].bookmark_index, Some(0));
        assert_eq!(closed[1].count, 3);
        let tree = rows(
            &names,
            &HashSet::from(["feature".into(), "feature/auth".into()]),
            false,
        );
        assert_eq!(tree[3].count, 2);
        assert_eq!(
            (&*tree[4].name, tree[4].depth, tree[4].bookmark_index),
            ("login", 2, Some(1))
        );
        assert_eq!(tree[4].path, names[1]);
        assert!(!tree.last().unwrap().expanded);
    }

    #[test]
    fn search_reveals_matches_and_preserves_empty_segments() {
        let names = ["team/api/login", "team//auth", "team/"].map(String::from);
        let tree = rows(&names, &HashSet::new(), true);
        assert_eq!(
            tree.iter()
                .filter_map(|row| row.bookmark_index)
                .collect::<Vec<_>>(),
            [1, 2, 0]
        );
        assert_eq!(tree.last().unwrap().name, "login");
        assert_eq!(rows(&names, &HashSet::from(["team".into()]), true).len(), 3);
    }
}
