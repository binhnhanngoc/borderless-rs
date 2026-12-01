use crate::models::Rect;

/// Represents an active top-level window and its owning process.
#[derive(Debug, Clone, Default)]
pub struct ProcessDetails {
    pub hwnd: isize,
    pub pid: u32,
    pub binary_name: String,
    pub window_title: String,
    pub window_class: String,
    pub description_override: String,
    pub made_borderless: bool,
    pub made_borderless_attempts: u32,
    pub manageable: bool,
    pub no_access: bool,
    pub original_location: Rect,
    pub original_style_standard: u32,
    pub original_style_extended: u32,
    pub current_style_standard: u32,
    pub current_style_extended: u32,
}

impl ProcessDetails {
    fn normalized_for_comparison(input: &str) -> String {
        input
            .trim()
            .to_lowercase()
            .replace(' ', "")
            .replace('_', "")
    }

    /// Formats the list entry identically to ProcessDetails.ToString().
    pub fn display_string(&self, view_all_details: bool) -> String {
        if !self.description_override.is_empty() {
            return self.description_override.clone();
        }

        let trimmed_title = self.window_title.trim();

        if view_all_details {
            let extra = format!(
                " [{:08X}.{:08X}]",
                self.current_style_standard, self.current_style_extended
            );
            return if trimmed_title.is_empty() {
                format!("{} [#{}]{}", self.binary_name, self.pid, extra)
            } else {
                format!(
                    "{} [{}, #{}]{}",
                    trimmed_title, self.binary_name, self.pid, extra
                )
            };
        }

        if trimmed_title.is_empty() {
            return self.binary_name.clone();
        }

        let title_cmp = Self::normalized_for_comparison(trimmed_title);
        let bin_cmp = Self::normalized_for_comparison(&self.binary_name);

        let dissimilar = if title_cmp.chars().count() >= 5 && bin_cmp.chars().count() >= 5 {
            let t5: String = title_cmp.chars().take(5).collect();
            let b5: String = bin_cmp.chars().take(5).collect();
            t5 != b5
        } else {
            true
        };

        if dissimilar {
            format!("{} [{}]", trimmed_title, self.binary_name)
        } else {
            trimmed_title.to_string()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn process_display_string_hides_similar_binary_name() {
        let pd = ProcessDetails {
            hwnd: 1,
            pid: 99,
            binary_name: "notepad".into(),
            window_title: "Notepad - Untitled".into(),
            current_style_standard: 0x14CF0000,
            current_style_extended: 0x00000100,
            ..Default::default()
        };
        assert_eq!(pd.display_string(false), "Notepad - Untitled");
        assert_eq!(
            pd.display_string(true),
            "Notepad - Untitled [notepad, #99] [14CF0000.00000100]"
        );
    }

    #[test]
    fn process_display_string_shows_dissimilar_binary_name() {
        let pd = ProcessDetails {
            hwnd: 1,
            pid: 123,
            binary_name: "hl2".into(),
            window_title: "Portal 2".into(),
            ..Default::default()
        };
        assert_eq!(pd.display_string(false), "Portal 2 [hl2]");
    }
}
