use super::super::SettingsSection;
use super::SettingsItem;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SettingsDestination {
    Section(SettingsSection),
    Item(SettingsItem),
}

impl SettingsDestination {
    /// Every section for a blank query; otherwise the sections and settings whose text contains each query word.
    pub(crate) fn matching(query: &str) -> Vec<Self> {
        let sections = SettingsSection::ALL.into_iter().map(Self::Section);
        let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
        if words.is_empty() {
            return sections.collect();
        }
        sections
            .chain(SettingsItem::ALL.into_iter().map(Self::Item))
            .filter(|destination| {
                let text = destination.search_text().to_lowercase();
                words.iter().all(|word| text.contains(word))
            })
            .collect()
    }

    pub(crate) fn section(self) -> SettingsSection {
        match self {
            Self::Section(section) => section,
            Self::Item(item) => item.section(),
        }
    }

    pub(crate) fn item(self) -> Option<SettingsItem> {
        match self {
            Self::Section(_) => None,
            Self::Item(item) => Some(item),
        }
    }

    pub(crate) fn title(self) -> String {
        match self {
            Self::Section(section) => section.label(),
            Self::Item(item) => item.title(),
        }
    }

    fn search_text(self) -> String {
        match self {
            Self::Section(_) => self.title(),
            Self::Item(item) => format!("{} {}", item.title(), item.section().label()),
        }
    }
}
