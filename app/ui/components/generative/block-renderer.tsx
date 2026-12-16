import type { GenerativeAction, GenerativeBlock } from '@/api/types';
import { BarsBlockView, FlowBlockView, GraphBlockView } from './chart-blocks';
import {
    ActionButtonBlockView,
    CheckableListView,
    MathBlockView,
    NoteBlockView,
    QuizBlockView,
    TableBlockView,
    TimelineBlockView,
} from './content-blocks';
import { HtmlBlockView } from './html-block';

export const BlockRenderer = ({
    block,
    blockIndex = 0,
    animateBuild = false,
    accentColor,
    onAction,
}: {
    block: GenerativeBlock;
    blockIndex?: number;
    animateBuild?: boolean;
    accentColor: string;
    onAction: (action: GenerativeAction) => void;
}) => {
    switch (block.kind) {
        case 'note':
            return <NoteBlockView text={block.text} tone={block.tone} accentColor={accentColor} />;
        case 'list':
            return (
                <CheckableListView
                    items={block.items}
                    ordered={block.ordered}
                    checkable={block.checkable}
                    accentColor={accentColor}
                />
            );
        case 'bars':
            return (
                <BarsBlockView
                    bars={block.bars}
                    unit={block.unit}
                    blockIndex={blockIndex}
                    animateBuild={animateBuild}
                    accentColor={accentColor}
                />
            );
        case 'graph':
            return (
                <GraphBlockView
                    plots={block.plots}
                    dots={block.dots}
                    xLabel={block.xLabel}
                    yLabel={block.yLabel}
                    accentColor={accentColor}
                />
            );
        case 'flow':
            return (
                <FlowBlockView nodes={block.nodes} links={block.links} accentColor={accentColor} />
            );
        case 'table':
            return <TableBlockView columns={block.columns} rows={block.rows} />;
        case 'timeline':
            return <TimelineBlockView events={block.events} accentColor={accentColor} />;
        case 'quiz':
            return <QuizBlockView questions={block.questions} accentColor={accentColor} />;
        case 'math':
            return <MathBlockView steps={block.steps} />;
        case 'button':
            return (
                <ActionButtonBlockView
                    label={block.label}
                    action={block.action}
                    accentColor={accentColor}
                    onAction={onAction}
                />
            );
        case 'html':
            return (
                <HtmlBlockView
                    html={block.html}
                    initialHeight={block.height}
                    accentColor={accentColor}
                    onAction={onAction}
                />
            );
    }
};
