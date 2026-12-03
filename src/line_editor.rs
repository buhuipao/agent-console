use crossterm::event::KeyCode;

#[derive(Clone, Debug)]
pub struct LineEditor {
    value: String,
    // Byte offset at a UTF-8 character boundary.
    cursor: usize,
}

impl<T: Into<String>> From<T> for LineEditor {
    fn from(value: T) -> Self {
        let value = value.into();
        Self {
            cursor: value.len(),
            value,
        }
    }
}

impl LineEditor {
    pub fn value(&self) -> &str {
        &self.value
    }

    pub fn view(&self, columns: usize) -> crate::WorkspaceEditorView {
        crate::workspace_editor_view(
            &self.value,
            self.value[..self.cursor].chars().count(),
            columns,
        )
    }

    /// Returns true when the text changes.
    pub fn edit(&mut self, key: KeyCode) -> bool {
        match key {
            KeyCode::Left | KeyCode::Backspace if self.cursor > 0 => {
                let end = self.cursor;
                self.cursor = self.value[..end].char_indices().next_back().unwrap().0;
                if key == KeyCode::Backspace {
                    self.value.replace_range(self.cursor..end, "");
                    return true;
                }
            }
            KeyCode::Right if self.cursor < self.value.len() => {
                self.cursor += self.value[self.cursor..].chars().next().unwrap().len_utf8();
            }
            KeyCode::Char(character) => {
                self.value.insert(self.cursor, character);
                self.cursor += character.len_utf8();
                return true;
            }
            KeyCode::Delete if self.cursor < self.value.len() => {
                self.value.remove(self.cursor);
                return true;
            }
            KeyCode::Home => self.cursor = 0,
            KeyCode::End => self.cursor = self.value.len(),
            _ => {}
        }
        false
    }
}
