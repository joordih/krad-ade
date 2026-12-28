import type { Twig } from "../../state/sessionTree";

export function TwigLines({ twig }: { twig: Twig }) {
  return (
    <span className="twig" aria-hidden="true">
      {twig.worker && twig.nextSession && <span className="twig-trunk" />}
      <span className={twig.worker ? "twig-bend worker" : "twig-bend"} />
      {twig.worker ? twig.nextWorker && <span className="twig-trunk worker" /> : twig.nextSession && <span className="twig-trunk" />}
    </span>
  );
}
