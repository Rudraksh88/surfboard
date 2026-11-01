import QtQuick

// A form row with a pop-up button on its trailing edge (PopupRow.svelte).
FormRow {
    id: row

    property var options: []

    function optionLabel(v) {
        for (let i = 0; i < options.length; i++)
            if (options[i].value === v) return options[i].label;
        return String(v);
    }

    format: v => optionLabel(v)

    PopupButton {
        value: row.current
        options: row.options
        onChosen: v => row.sendCommit(v)
    }
}
