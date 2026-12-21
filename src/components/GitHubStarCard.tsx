import { Button, Card } from "antd";
import { Github, Star } from "lucide-react";
import type { I18n } from "../i18n";
import projectFollowImage from "../assets/project-follow.png";

type GitHubStarCardProps = {
  t: I18n;
  busy: boolean;
  onOpen: () => void | Promise<unknown>;
};

export function GitHubStarCard({ t, busy, onOpen }: GitHubStarCardProps) {
  return (
    <Card className="settings-band github-star-band">
      <div className="github-star-copy">
        <span className="github-star-icon" aria-hidden="true">
          <Github size={22} />
        </span>
        <div>
          <h2>{t.githubStarTitle}</h2>
          <p>{t.githubStarHint}</p>
        </div>
      </div>
      <Button
        type="primary"
        icon={<Star size={17} />}
        onClick={() => void onOpen()}
        disabled={busy}
        title={t.githubStarButtonHint}
        aria-label={t.githubStarButtonHint}
      >
        {t.githubStarButton}
      </Button>
    </Card>
  );
}

export function ProjectFollowCard({ t }: { t: I18n }) {
  return (
    <Card className="settings-band project-follow-band">
      <div className="project-follow-copy">
        <h2>{t.projectFollowTitle}</h2>
        <p>{t.projectFollowHint}</p>
      </div>
      <img src={projectFollowImage} alt={t.projectFollowImageAlt} width={144} height={144} />
    </Card>
  );
}
