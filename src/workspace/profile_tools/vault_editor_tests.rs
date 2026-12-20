use iced::futures::{StreamExt, executor::block_on};
use kortty_vault::Vault;

use super::*;
use crate::vault_window::{Field, Message as VaultMessage, SecretEdit};

fn finish_mutation(workspace: &mut Workspace, parent: window::Id, task: Task<Message>) {
    let mut actions = iced_runtime::task::into_stream(task).expect("vault mutation task");
    while let Some(action) = block_on(actions.next()) {
        if let iced_runtime::Action::Output(Message::Vault(
            id,
            message @ VaultMessage::Completed(_),
        )) = action
        {
            assert_eq!(id, parent);
            let _ = workspace.update_vault(id, message);
            return;
        }
    }
    panic!("expected a vault mutation completion");
}

#[test]
fn credential_editor_owns_its_draft_and_rejects_stale_child_messages() {
    let profile = crate::snippets::tests::Profile::new();
    let path = profile.0.join("vault.bin");
    let vault = Vault::create(&path, b"native-credential-fixture-master").unwrap();
    let original = std::fs::read(&path).unwrap();
    let mut workspace = Workspace {
        vault: Some(VaultWindow::with_unlocked_fixture(path.clone(), vault)),
        ..Workspace::default()
    };
    let (main, _) = workspace.open_window(false);
    let _ = workspace.show_vault(main);
    let parent = workspace.vault_id.unwrap();
    assert_eq!(workspace.placed_dialog_owner(parent), Some(main));
    assert!(workspace.native_application_modal(main).is_none());

    let _ = workspace.update_vault(parent, VaultMessage::NewEntry);
    let abandoned = workspace.vault_editor_id.unwrap();
    assert_eq!(workspace.title(abandoned), "Add Credentials");
    assert_eq!(workspace.placed_dialog_modal_owner(abandoned), Some(parent));
    assert_eq!(
        workspace.native_application_modal(parent).unwrap().0,
        abandoned
    );
    assert!(workspace.profile_tool_view(abandoned).is_some());
    let _ = workspace.update_vault(
        abandoned,
        VaultMessage::Field(Field::Label("Abandoned".into())),
    );
    let _ = workspace.update_vault(abandoned, VaultMessage::Close);
    assert_eq!(workspace.vault_editor_id, Some(abandoned));
    let _ = workspace.update_vault(abandoned, VaultMessage::KeepEditing);
    let _ = workspace.update_vault(abandoned, VaultMessage::CancelEdit);
    assert!(workspace.vault_editor_id.is_none());
    assert_eq!(std::fs::read(&path).unwrap(), original);

    let _ = workspace.update_vault(parent, VaultMessage::NewEntry);
    let editor = workspace.vault_editor_id.unwrap();
    assert_ne!(editor, abandoned);
    let _ = workspace.update_vault(
        editor,
        VaultMessage::Field(Field::Label("Saved fixture".into())),
    );
    let _ = workspace.update_vault(
        editor,
        VaultMessage::Field(Field::Username("operator".into())),
    );
    let _ = workspace.update_vault(
        editor,
        VaultMessage::Field(Field::Secret(SecretEdit::new(
            "private-fixture-password".into(),
        ))),
    );
    let _ = workspace.update_vault(
        editor,
        VaultMessage::Field(Field::Description(iced::widget::text_editor::Action::Edit(
            iced::widget::text_editor::Edit::Paste(Arc::new("First line\nSecond line".into())),
        ))),
    );
    for wrong_surface in [parent, abandoned] {
        let _ = workspace.update_vault(
            wrong_surface,
            VaultMessage::Field(Field::Label("Wrong surface".into())),
        );
        let _ = workspace.update_vault(wrong_surface, VaultMessage::SaveEntry);
    }
    assert_eq!(std::fs::read(&path).unwrap(), original);
    let save = workspace.update_vault(editor, VaultMessage::SaveEntry);
    assert!(workspace.vault.as_ref().unwrap().busy());
    assert_eq!(workspace.vault_editor_id, Some(editor));
    finish_mutation(&mut workspace, parent, save);
    assert!(workspace.vault_editor_id.is_none());
    let saved = std::fs::read(&path).unwrap();
    assert_ne!(saved, original);
    let choices = workspace.vault.as_ref().unwrap().choices(Kind::Password);
    assert_eq!(choices.len(), 1);
    assert_eq!(choices[0].label, "Saved fixture");
    let credential = choices[0].id.clone();

    let _ = workspace.update_vault(parent, VaultMessage::Select(credential.clone()));
    let _ = workspace.update_vault(parent, VaultMessage::EditSelected);
    let editor = workspace.vault_editor_id.unwrap();
    assert_eq!(workspace.title(editor), "Edit Credentials");
    let _ = workspace.update_vault(
        editor,
        VaultMessage::Field(Field::Label("Renamed fixture".into())),
    );
    let save = workspace.update_vault(editor, VaultMessage::SaveEntry);
    finish_mutation(&mut workspace, parent, save);
    let vault = workspace.vault.as_ref().unwrap();
    assert_eq!(vault.choices(Kind::Password)[0].id, credential);
    assert_eq!(vault.choices(Kind::Password)[0].label, "Renamed fixture");
    let endpoint = LoginTarget {
        host: "fixture.invalid".into(),
        port: 22,
        username: "operator".into(),
    };
    assert_eq!(
        vault
            .resolve(&credential, Kind::Password, &endpoint)
            .unwrap()
            .as_str(),
        "private-fixture-password"
    );

    let renamed = std::fs::read(&path).unwrap();
    let _ = workspace.update_vault(parent, VaultMessage::Lock);
    let reopened = Vault::unlock(&path, b"native-credential-fixture-master").unwrap();
    assert_eq!(
        reopened.get(&credential).unwrap().description,
        "First line\nSecond line"
    );
    workspace.vault = Some(VaultWindow::with_unlocked_fixture(path.clone(), reopened));
    let _ = workspace.update_vault(parent, VaultMessage::Select(credential));
    let _ = workspace.update_vault(parent, VaultMessage::DeleteEntry);
    let delete = workspace.vault_editor_id.unwrap();
    assert_eq!(workspace.title(delete), "Delete Credential");
    let _ = workspace.update_vault(editor, VaultMessage::ConfirmDelete);
    let _ = workspace.update_vault(parent, VaultMessage::ConfirmDelete);
    assert_eq!(std::fs::read(&path).unwrap(), renamed);
    let _ = workspace.update_vault(delete, VaultMessage::CancelEdit);
    assert!(workspace.vault_editor_id.is_none());
    assert_eq!(std::fs::read(&path).unwrap(), renamed);
    let _ = workspace.update_vault(parent, VaultMessage::DeleteEntry);
    let delete = workspace.vault_editor_id.unwrap();
    let task = workspace.update_vault(delete, VaultMessage::ConfirmDelete);
    finish_mutation(&mut workspace, parent, task);
    assert!(workspace.vault_editor_id.is_none());
    assert!(
        workspace
            .vault
            .as_ref()
            .unwrap()
            .choices(Kind::Password)
            .is_empty()
    );
}
