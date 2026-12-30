export interface Choice {
  value: string;
  title: string;
  detail?: string;
}

/** One choice among files, with the arrow keys like any group of radios. */
export function FileList(props: {
  legend: string;
  name: string;
  choices: Choice[];
  chosen: string;
  onChoose: (value: string) => void;
}) {
  return (
    <fieldset className="choices">
      <legend>{props.legend}</legend>
      <div className="scroll">
        {props.choices.map((choice) => (
          <label key={choice.value} title={choice.detail}>
            <input
              type="radio"
              name={props.name}
              checked={props.chosen === choice.value}
              onChange={() => props.onChoose(choice.value)}
            />
            <span className="what">
              <span>{choice.title}</span>
              {choice.detail && <small>{choice.detail}</small>}
            </span>
          </label>
        ))}
      </div>
    </fieldset>
  );
}
