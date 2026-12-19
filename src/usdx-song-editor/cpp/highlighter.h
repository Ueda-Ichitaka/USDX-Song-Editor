// About me: declaration of the lyrics highlighter of the new-song lyrics
// step (UI_SPEC 4.13 step 3, task P10-06). QML's TextArea has no syntax
// highlighting, so the NewSong bridge attaches this QSyntaxHighlighter to
// the text field's document: every "|" (a syllable split) is drawn bold in
// the given colour.

#pragma once
#include <QColor>
#include <QQuickTextDocument>

// Attaches the split highlighter to the document of a QML text field, or
// gives the attached one the new colour; a null document does nothing.
void usdx_attach_split_highlighter(QQuickTextDocument* document, const QColor& color);
