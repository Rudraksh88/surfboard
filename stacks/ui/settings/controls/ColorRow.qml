import QtQuick

// A form row with a colour well (ColorRow.svelte).
FormRow {
    id: row

    ColorWell {
        value: row.current !== undefined ? String(row.current) : "#000000"
        onPreview: color => row.sendPreview(color)
        onCommit: color => row.sendCommit(color)
    }
}
