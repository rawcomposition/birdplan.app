import SpeciesThumb from "components/SpeciesThumb";
import { useSpeciesImages } from "hooks/useSpeciesImages";

type Props = {
  code: string;
  name: string;
};

export default function SpeciesPhoto({ code, name }: Props) {
  const { getSpeciesImg } = useSpeciesImages();
  const photo = getSpeciesImg(code, "900");

  if (!photo) return null;

  return (
    <div className="relative">
      <SpeciesThumb img={photo} name={name} className="w-full rounded-none bg-muted" />
      {photo.by && (
        <div className="absolute right-0 bottom-0 max-w-full truncate rounded-tl-md bg-foreground/60 px-2 py-1 text-xs text-background">
          Photo by {photo.by}
        </div>
      )}
    </div>
  );
}
