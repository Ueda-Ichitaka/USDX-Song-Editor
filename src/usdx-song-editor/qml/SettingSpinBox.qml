// About me: one number row of the Settings page (UI_SPEC 4.10): a spin box
// with the unit as a label right of it. The spin box counts in steps of
// `step` (0.1 or 0.5 for decimals), shows the value times `factor` (100
// turns a stored share into percent) and hands a changed value to the
// document's setSetting under `key`; the shown value follows the document's
// settingValues, so a refused value springs back.

import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import io.github.ueda_ichitaka.UsdxSongEditor as Usdx

RowLayout {
    id: row

    property Usdx.SongDocument document
    property string key
    // The range and step as shown (after the factor).
    property real from: 0
    property real to: 100
    property real step: 1
    property real factor: 1
    property string unit

    // The stored value as shown, from the document.
    readonly property real shownValue: {
        const values = row.document ? row.document.settingValues : undefined;
        return values && values[row.key] !== undefined ? values[row.key] * row.factor : row.from;
    }
    readonly property int decimals: row.step < 1 ? 1 : 0

    // The spin box, for the self-test.
    property alias spinBox: box

    spacing: Kirigami.Units.smallSpacing

    Usdx.Metrics {
        id: metrics
    }

    QQC2.SpinBox {
        id: box

        objectName: "setting_" + row.key
        Layout.preferredWidth: metrics.settingsSpinBoxWidth
        editable: true
        from: Math.round(row.from / row.step)
        to: Math.round(row.to / row.step)
        stepSize: 1
        value: Math.round(row.shownValue / row.step)

        textFromValue: function (value, locale) {
            return Number(value * row.step).toLocaleString(locale, "f", row.decimals);
        }
        valueFromText: function (text, locale) {
            return Math.round(Number.fromLocaleString(locale, text) / row.step);
        }
        validator: DoubleValidator {
            bottom: row.from
            top: row.to
            decimals: row.decimals
        }

        onValueModified: {
            row.document.setSetting(row.key, value * row.step / row.factor);
            value = Qt.binding(() => Math.round(row.shownValue / row.step));
        }
    }

    QQC2.Label {
        text: row.unit
    }
}
