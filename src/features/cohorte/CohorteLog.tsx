// The live log (follow-a-ticket FR-6 to FR-9). What it holds is what an agent read or ran, so
// anything a repository contains: drawn as plain text only (SEC-1), and not announced line by line.

import { useLayoutEffect, useRef, useState } from 'react';
import type { CohorteLog as Log, CohorteRun } from '../../../contract/cohorte-tickets';
import { retryLog, useCohorteLogStore } from '../../lib/cohorteLogStore';
import { Button } from '../../ui/Button';
import { ACTIVITY_WORDS, holdLog, isAtEnd, kindWord, logHeading, type LogView } from './cohorte-activity';
import './cohorte-activity.css';
import './cohorte-detail.css';

export default function CohorteLog({ runs, now }: { runs: CohorteRun[]; now: number }) {
  const log = useCohorteLogStore((s) => s.log);
  const start = useCohorteLogStore((s) => s.start);
  const failed = useCohorteLogStore((s) => s.failed);
  const [held, setHeld] = useState<LogView | null>(null);
  const block = useRef<HTMLDivElement>(null);
  const latest: LogView | null = log && { log, start, heading: logHeading(log, runs, now) };
  const view = held ?? latest;

  // A follow that starts over holds nothing of the one before.
  useLayoutEffect(() => {
    if (!log) setHeld(null);
  }, [log]);

  useLayoutEffect(() => {
    const el = block.current;
    if (el && !held) el.scrollTop = el.scrollHeight;
  }, [log, held]);

  const onScroll = () => {
    const el = block.current;
    if (el && latest) setHeld((was) => holdLog(was, latest, isAtEnd(el)));
  };
  const toNewest = () => {
    setHeld(null);
    block.current?.focus();
  };

  return (
    <div className="cohorte-log">
      <div className="cohorte-section__head">
        <h3 className="cohorte-plan__label">{view?.heading.label ?? ACTIVITY_WORDS.log}</h3>
        {!!view?.heading.figure && (
          <span className={view.heading.live ? 'cohorte-log__figure cohorte-log__figure--live' : 'cohorte-log__figure'}>{view.heading.figure}</span>
        )}
      </div>
      <div className="cohorte-log__frame">
        <div ref={block} className="cohorte-log__block" role="region" aria-label={ACTIVITY_WORDS.log} tabIndex={0} onScroll={onScroll}>
          <Lines view={view} failed={failed} />
        </div>
        {held && (
          <span className="cohorte-log__newest">
            <Button size="sm" onClick={toNewest}>
              {ACTIVITY_WORDS.newest}
            </Button>
          </span>
        )}
      </div>
      {failed && (
        <div className="cohorte-log__failed" role="status">
          <p>{ACTIVITY_WORDS.failed}</p>
          <Button size="sm" onClick={retryLog}>
            {ACTIVITY_WORDS.retry}
          </Button>
        </div>
      )}
    </div>
  );
}

function Lines({ view, failed }: { view: { log: Log; start: number } | null; failed: boolean }) {
  if (!view) return failed ? null : <p className="cohorte-log__muted">{ACTIVITY_WORDS.reading}</p>;
  if (!view.log.run) return <p className="cohorte-log__muted">{ACTIVITY_WORDS.nothingRan}</p>;
  return (
    <>
      {view.log.lines.map((line, i) => (
        <div key={view.start + i} className={`cohorte-log__line cohorte-log__line--${line.kind}`}>
          <span className="cohorte-log__kind">{kindWord(line.kind)}</span>
          <p className="cohorte-log__text">
            {line.text}
            {line.cut && (
              <>
                {' '}
                <span className="cohorte-log__muted">{ACTIVITY_WORDS.shortenedLine}</span>
              </>
            )}
          </p>
        </div>
      ))}
    </>
  );
}
