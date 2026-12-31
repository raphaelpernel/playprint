import { Icon } from "../icons";
import { initialOf } from "../nickname";

/** At the bottom of the menu: who plays here, and the way to change it. */
export function Profile(props: { name: string | null; onOpen: () => void }) {
  const { name } = props;
  return (
    <button type="button" id="profile" className="profile" onClick={props.onOpen}>
      <span className="avatar" aria-hidden="true">
        {name ? initialOf(name) : <Icon name="user" />}
      </span>
      <span className="profile-words">
        <strong className="cut" title={name ?? undefined}>
          <bdi>{name ?? "Profil local"}</bdi>
        </strong>
        <span className="cut">{name ? "Profil local" : "Ajouter un pseudo"}</span>
      </span>
    </button>
  );
}
