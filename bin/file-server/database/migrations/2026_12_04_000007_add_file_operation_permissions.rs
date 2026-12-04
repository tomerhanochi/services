use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("user_mount_access", |table| {
            table.boolean("can_create").default(false);
            table.boolean("can_rename").default(false);
            table.boolean("can_modify").default(false);
            table.boolean("can_delete").default(false);
        })
        .await?;

    // Preserve each existing user's explicitly granted legacy write permission.
    tx.query("UPDATE user_mount_access SET can_create = can_write, can_rename = can_write, can_modify = can_write, can_delete = can_write")
        .statement()
        .await?;
    Ok(())
}
