//! The app's asset source: gpui-kit's default icons plus the extra Lucide
//! icons Dotnote uses. Only the icons listed here are embedded in the binary.

use std::borrow::Cow;

use gpui_kit::{AssetSource, Result, SharedString};

// Icons that gpui-kit's default set doesn't include. Add a name here before using it,
// otherwise the icon renders blank.
gpui_kit::assets::icon_assets!(
    ExtraIcons,
    [
        Bold,
        CalendarDays,
        Clock,
        CircleX,
        Close,
        CloudCheck,
        CloudOff,
        Code,
        Columns2,
        CopyMinus,
        Ellipsis,
        Eye,
        FileDown,
        FolderPlus,
        GitBranch,
        Heading1,
        Heading2,
        Heading3,
        ImagePlus,
        Italic,
        Layers,
        Link,
        List,
        ListOrdered,
        ListTodo,
        Lock,
        LockOpen,
        Monitor,
        NotebookPen,
        PenLine,
        Pin,
        Quote,
        SquareCode,
        SquarePen,
        Strikethrough,
        Table,
        Trash,
    ]
);

pub struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some(bytes) = ExtraIcons.load(path)? {
            return Ok(Some(bytes));
        }
        gpui_kit::assets::Assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut paths = gpui_kit::assets::Assets.list(path)?;
        paths.extend(ExtraIcons.list(path)?);
        paths.sort();
        paths.dedup();
        Ok(paths)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::assets::IconName;

    /// Every icon the app draws must load: a missing one renders blank and logs an
    /// error each frame. Add an icon you use to this list (and to `ExtraIcons` if
    /// gpui-kit's default set doesn't have it).
    #[test]
    fn every_icon_the_app_uses_loads() {
        let used = [
            IconName::Bold,
            IconName::CalendarDays,
            IconName::Check,
            IconName::ChevronDown,
            IconName::ChevronRight,
            IconName::ChevronsUpDown,
            IconName::Clock,
            IconName::CircleX,
            IconName::Close,
            IconName::CloudCheck,
            IconName::CloudOff,
            IconName::Code,
            IconName::Columns2,
            IconName::Ellipsis,
            IconName::Eye,
            IconName::FileDown,
            IconName::FileText,
            IconName::Folder,
            IconName::FolderOpen,
            IconName::FolderPlus,
            IconName::GitBranch,
            IconName::Heading1,
            IconName::Heading2,
            IconName::Heading3,
            IconName::ImagePlus,
            IconName::Italic,
            IconName::Layers,
            IconName::Link,
            IconName::List,
            IconName::ListOrdered,
            IconName::ListTodo,
            IconName::Lock,
            IconName::LockOpen,
            IconName::Minus,
            IconName::Monitor,
            IconName::Moon,
            IconName::NotebookPen,
            IconName::PanelLeft,
            IconName::PenLine,
            IconName::Pin,
            IconName::Plus,
            IconName::Quote,
            IconName::RefreshCw,
            IconName::Search,
            IconName::SquareCode,
            IconName::SquarePen,
            IconName::Strikethrough,
            IconName::Sun,
            IconName::Table,
            IconName::Trash,
            IconName::WindowClose,
            IconName::WindowMaximize,
            IconName::WindowMinimize,
            IconName::WindowRestore,
        ];
        let missing: Vec<_> = used
            .iter()
            .map(|icon| icon.path())
            .filter(|path| !matches!(AppAssets.load(path), Ok(Some(_))))
            .collect();
        assert!(missing.is_empty(), "not embedded: {missing:?}");
    }
}
