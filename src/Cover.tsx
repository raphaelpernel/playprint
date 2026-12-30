import { useState, type ReactNode } from "react";
import { pictureAddress } from "./api";
import { useArt } from "./covers";
import { initials } from "./format";

/** The picture of a game, or its initials when there is none or when it cannot
 *  be shown. `data-art` says which, for the crop. */
export function Cover(props: {
  game: number | undefined;
  title: string;
  /** Prefers the wide picture, which has no printed title. */
  wide?: boolean;
  children?: ReactNode;
}) {
  const { game } = props;
  const art = useArt(game);
  const [failed, setFailed] = useState<string[]>([]);

  const order = props.wide ? (["wide", "cover"] as const) : (["cover", "wide"] as const);
  const found = order.flatMap((kind) => {
    const picture = art?.[kind];
    if (!picture || game === undefined) return [];
    const address = pictureAddress(game, kind, picture);
    return failed.includes(address) ? [] : [{ kind, address, picture }];
  })[0];

  return (
    <div className="cover" data-art={found?.kind ?? "none"}>
      {found ? (
        <img
          key={found.address}
          src={found.address}
          width={found.picture.width}
          height={found.picture.height}
          alt=""
          loading="lazy"
          decoding="async"
          draggable={false}
          onLoad={(event) => event.currentTarget.classList.add("shown")}
          onError={() => setFailed((before) => [...before, found.address])}
        />
      ) : (
        <span aria-hidden="true">{initials(props.title)}</span>
      )}
      {props.children}
    </div>
  );
}
