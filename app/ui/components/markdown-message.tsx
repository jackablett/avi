import { useState, type ReactNode } from 'react';
import ReactMarkdown from 'react-markdown';
import remarkGfm from 'remark-gfm';
import hljs from 'highlight.js/lib/core';
import bash from 'highlight.js/lib/languages/bash';
import css from 'highlight.js/lib/languages/css';
import diff from 'highlight.js/lib/languages/diff';
import go from 'highlight.js/lib/languages/go';
import java from 'highlight.js/lib/languages/java';
import javascript from 'highlight.js/lib/languages/javascript';
import json from 'highlight.js/lib/languages/json';
import markdown from 'highlight.js/lib/languages/markdown';
import python from 'highlight.js/lib/languages/python';
import rust from 'highlight.js/lib/languages/rust';
import sql from 'highlight.js/lib/languages/sql';
import typescript from 'highlight.js/lib/languages/typescript';
import xml from 'highlight.js/lib/languages/xml';
import yaml from 'highlight.js/lib/languages/yaml';
import { Check, Copy } from 'lucide-react';
import { aviApi } from '@/api/client';

hljs.registerLanguage('bash', bash);
hljs.registerLanguage('sh', bash);
hljs.registerLanguage('zsh', bash);
hljs.registerLanguage('css', css);
hljs.registerLanguage('diff', diff);
hljs.registerLanguage('go', go);
hljs.registerLanguage('java', java);
hljs.registerLanguage('javascript', javascript);
hljs.registerLanguage('js', javascript);
hljs.registerLanguage('jsx', javascript);
hljs.registerLanguage('json', json);
hljs.registerLanguage('markdown', markdown);
hljs.registerLanguage('md', markdown);
hljs.registerLanguage('python', python);
hljs.registerLanguage('py', python);
hljs.registerLanguage('rust', rust);
hljs.registerLanguage('rs', rust);
hljs.registerLanguage('sql', sql);
hljs.registerLanguage('typescript', typescript);
hljs.registerLanguage('ts', typescript);
hljs.registerLanguage('tsx', typescript);
hljs.registerLanguage('xml', xml);
hljs.registerLanguage('html', xml);
hljs.registerLanguage('yaml', yaml);
hljs.registerLanguage('yml', yaml);

interface MarkdownMessageProps {
    content: string;
}

const escapeHtml = (input: string): string =>
    input.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');

const CodeBlock = ({ className, children }: { className?: string; children?: ReactNode }) => {
    const [copied, setCopied] = useState(false);
    const raw = String(children ?? '').replace(/\n$/, '');
    const langMatch = /language-([\w-]+)/.exec(className ?? '');
    const lang = langMatch?.[1];
    const isBlock = Boolean(lang) || raw.includes('\n');

    if (!isBlock) {
        return <code>{children}</code>;
    }

    let highlighted = escapeHtml(raw);
    try {
        if (lang && hljs.getLanguage(lang)) {
            highlighted = hljs.highlight(raw, { language: lang }).value;
        } else if (raw.length <= 4000) {
            highlighted = hljs.highlightAuto(raw).value;
        }
    } catch {
        highlighted = escapeHtml(raw);
    }

    const handleCopy = async () => {
        try {
            await aviApi.copyToClipboard(raw);
            setCopied(true);
            window.setTimeout(() => setCopied(false), 1500);
        } catch {
            await navigator.clipboard.writeText(raw);
            setCopied(true);
            window.setTimeout(() => setCopied(false), 1500);
        }
    };

    return (
        <div className="relative group my-2 rounded-xl overflow-hidden border border-[var(--avi-border)] bg-[var(--avi-code-bg)]">
            <div className="flex items-center justify-between px-3 py-1.5 text-[11px] text-[var(--avi-text-muted)] border-b border-[var(--avi-border)]">
                <span className="font-mono">{lang ?? 'code'}</span>
                <button
                    type="button"
                    onClick={handleCopy}
                    className="inline-flex items-center gap-1 rounded px-1.5 py-0.5 hover:bg-[var(--avi-surface-hover)] hover:text-[var(--avi-text)] transition-colors cursor-pointer"
                >
                    {copied ? (
                        <Check className="w-3 h-3 text-[var(--avi-success)]" />
                    ) : (
                        <Copy className="w-3 h-3" />
                    )}
                    <span>{copied ? 'Copied' : 'Copy'}</span>
                </button>
            </div>
            <pre className="!m-0 !border-0 !rounded-none !bg-transparent">
                <code className="selectable" dangerouslySetInnerHTML={{ __html: highlighted }} />
            </pre>
        </div>
    );
};

export const MarkdownMessage = ({ content }: MarkdownMessageProps) => (
    <div className="avi-prose selectable">
        <ReactMarkdown
            remarkPlugins={[remarkGfm]}
            components={{
                code: (props) => (
                    <CodeBlock className={props.className}>{props.children}</CodeBlock>
                ),
                pre: (props) => <>{props.children}</>,
            }}
        >
            {content}
        </ReactMarkdown>
    </div>
);
