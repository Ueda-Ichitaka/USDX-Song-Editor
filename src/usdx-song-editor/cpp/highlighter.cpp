// About me: the lyrics highlighter of the new-song lyrics step (UI_SPEC 4.13
// step 3, task P10-06): a QSyntaxHighlighter that draws every "|" bold in
// one colour; see highlighter.h. It is owned by the text document, so it
// lives as long as the text field.

#include "highlighter.h"

#include <QFont>
#include <QSyntaxHighlighter>
#include <QTextCharFormat>
#include <QTextDocument>

namespace {

// SplitHighlighter colours the "|" characters of each text block.
class SplitHighlighter : public QSyntaxHighlighter {
public:
    SplitHighlighter(QTextDocument* document, const QColor& color)
        : QSyntaxHighlighter(document) {
        setColor(color);
    }

    void setColor(const QColor& color) {
        m_format.setForeground(color);
        m_format.setFontWeight(QFont::Bold);
        rehighlight();
    }

protected:
    void highlightBlock(const QString& text) override {
        for (qsizetype index = text.indexOf(QLatin1Char('|')); index >= 0;
             index = text.indexOf(QLatin1Char('|'), index + 1)) {
            setFormat(int(index), 1, m_format);
        }
    }

private:
    QTextCharFormat m_format;
};

}  // namespace

void usdx_attach_split_highlighter(QQuickTextDocument* document, const QColor& color) {
    if (document == nullptr || document->textDocument() == nullptr) {
        return;
    }
    QTextDocument* const text = document->textDocument();
    for (QObject* child : text->children()) {
        if (auto* highlighter = dynamic_cast<SplitHighlighter*>(child)) {
            highlighter->setColor(color);
            return;
        }
    }
    new SplitHighlighter(text, color);
}
