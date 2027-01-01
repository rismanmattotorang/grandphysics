import { useState } from "react";
import type { Challenge, Verdict } from "./core";
import { number } from "./format";

/** Predict first. The answer comes from running both settings, and nobody wrote it down. */
export function Question({ challenge, ask, leave }: { challenge: Challenge; ask: (i: number) => Verdict; leave: () => void }) {
  const [answer, setAnswer] = useState<{ pick: number; verdict: Verdict } | null>(null);
  const v = answer?.verdict;
  return (
    <section className="question" aria-labelledby="question">
      <h2 id="question">Predict first</h2>
      <p>{challenge.ask}</p>
      <div className="guesses" role="group" aria-labelledby="question">
        {challenge.options.map((o, i) => (
          <button
            key={o.text}
            type="button"
            className={v ? (i === v.right ? "guess right" : i === answer?.pick ? "guess wrong" : "guess") : "guess"}
            disabled={v !== undefined}
            onClick={() => setAnswer({ pick: i, verdict: ask(i) })}
          >
            <span>{o.text}</span>
            {v && i === v.right && <b>{i === answer?.pick ? "You were right" : "This one"}</b>}
            {v && i === answer?.pick && i !== v.right && <b>Your guess</b>}
          </button>
        ))}
      </div>
      <div aria-live="polite">
        {v && (
          <>
            <p>
              <strong>{challenge.reading}</strong> went from {number(v.before)} to {number(v.after)} {v.unit}.
            </p>
            <p>{challenge.why}</p>
            <button
              type="button"
              className="quiet"
              onClick={() => {
                setAnswer(null);
                leave();
              }}
            >
              Back to my own settings
            </button>
          </>
        )}
      </div>
    </section>
  );
}
