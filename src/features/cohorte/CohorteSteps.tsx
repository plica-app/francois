// The seven steps on one line (frames 108, 109). What a step says beyond its name is its tooltip,
// and the same text for a screen reader; on a narrow panel only the current one keeps its name.

import type { CohorteTicketDetail } from '../../../contract/cohorte-tickets';
import { StateIcon } from '../../ui/StateIcon';
import { stepViews } from './cohorte-steps';
import '../../ui/ui.css';
import './cohorte-ticket.css';

export default function CohorteSteps({ detail, now }: { detail: CohorteTicketDetail; now: number }) {
  return (
    <ol className="cohorte-steps" aria-label="Steps">
      {stepViews(detail, now).map((step) => {
        const classes = ['cohorte-step', `cohorte-step--${step.state}`];
        if (step.current) classes.push('cohorte-step--current');
        if (step.lost) classes.push('cohorte-step--lost');
        return (
          <li key={step.id} className={classes.join(' ')} aria-current={step.current ? 'step' : undefined} title={step.details}>
            <StateIcon kind={step.glyph} size={16} />
            <span className="cohorte-step__name" aria-hidden>
              {step.name}
            </span>
            {step.words !== '' && (
              <span className="cohorte-step__words" aria-hidden>
                {step.words}
              </span>
            )}
            <span className="sr-only">{step.current ? `${step.name}: ${step.words}. ${step.details}` : step.details}</span>
          </li>
        );
      })}
    </ol>
  );
}
