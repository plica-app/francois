// The red checks of a pull request (FR-12, SEC-1): the failed jobs and their first errors, the jobs
// that did not finish and how it can be repaired. Names and errors come from a CI: plain text only.

import type { CohorteRedChecks as RedChecks } from '../../../contract/cohorte-tickets';
import { StateIcon } from '../../ui/StateIcon';
import { DECIDE_WORDS, redView } from './cohorte-decide';
import './cohorte-decide.css';
import './cohorte-ticket.css';

export default function CohorteRedChecks({ red }: { red: RedChecks }) {
  const view = redView(red);
  return (
    <section className="cohorte-section cohorte-decide__section">
      <div className="cohorte-section__head">
        <h3 className="cohorte-decide__redtitle">{view.title}</h3>
        {!!view.figure && <span className="cohorte-decide__figure">{view.figure}</span>}
      </div>
      {view.jobs.map((job, i) => (
        <div key={i} className="cohorte-decide__item">
          <StateIcon kind="failed" size={16} />
          <div className="cohorte-decide__text">
            <div className="cohorte-decide__jobhead">
              <span className="cohorte-decide__what">{job.name}</span>
              {!!job.took && <span className="cohorte-decide__figure">{job.took}</span>}
            </div>
            {job.errors !== null ? (
              <pre className="scz cohorte-decide__errors" tabIndex={0} role="group" aria-label={`Errors of ${job.name}`}>
                {job.errors}
              </pre>
            ) : (
              <p className="cohorte-decide__muted">{job.why}</p>
            )}
          </div>
        </div>
      ))}
      {view.other.map((job, i) => (
        <p key={i} className="cohorte-decide__muted">
          {job.name} · {job.conclusion}
        </p>
      ))}
      <p className="cohorte-decide__what">{view.sentence}</p>
      {!!view.note && <p className="cohorte-decide__muted">{view.note}</p>}
      {view.cut && <p className="cohorte-decide__muted">{DECIDE_WORDS.shortened}</p>}
    </section>
  );
}
