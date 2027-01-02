import React from "react";
import Cropper, { Area } from "react-easy-crop";
import toast from "react-hot-toast";
import { Header, Body, Footer } from "components/Modal";
import Field from "components/Field";
import { Button } from "components/ui/button";
import { Slider } from "components/ui/slider";
import useProfilePhotoMutation from "hooks/useProfilePhotoMutation";
import { cropToJpeg } from "lib/image";
import { useModal } from "stores/modals";

const MIN_ZOOM = 1;
const MAX_ZOOM = 4;

type Props = {
  image: HTMLImageElement;
};

export default function CropPhoto({ image }: Props) {
  const { close } = useModal();
  const [crop, setCrop] = React.useState({ x: 0, y: 0 });
  const [zoom, setZoom] = React.useState(MIN_ZOOM);
  const [area, setArea] = React.useState<Area | null>(null);
  const mutation = useProfilePhotoMutation<Blob>("PUT", "Photo updated");

  React.useEffect(() => () => URL.revokeObjectURL(image.src), [image]);

  const handleSliderChange = (nextZoom: number) => {
    setCrop({ x: (crop.x * nextZoom) / zoom, y: (crop.y * nextZoom) / zoom });
    setZoom(nextZoom);
  };

  const handleSave = async () => {
    if (!area) return;
    try {
      mutation.mutate(await cropToJpeg(image, area), { onSuccess: close });
    } catch (error) {
      console.error(error);
      toast.error("Error processing photo");
    }
  };

  return (
    <>
      <Header subtitle="Drag to reposition your photo.">Crop photo</Header>
      <Body className="min-h-0">
        <div inert={mutation.isPending} className="space-y-4 pb-2">
          <div className="relative mx-auto aspect-square w-full max-w-[50vh] overflow-hidden rounded-lg bg-muted">
            <Cropper
              image={image.src}
              crop={crop}
              zoom={zoom}
              minZoom={MIN_ZOOM}
              maxZoom={MAX_ZOOM}
              aspect={1}
              keyboardStep={10}
              cropShape="round"
              showGrid={false}
              objectFit="cover"
              onCropChange={setCrop}
              onZoomChange={setZoom}
              onCropAreaChange={(_percentages, pixels) => setArea(pixels)}
              cropperProps={{ "aria-label": "Crop position, use the arrow keys to move", role: "group" }}
            />
          </div>
          <Field label="Zoom" isGroup>
            <Slider
              aria-label="Zoom"
              min={MIN_ZOOM}
              max={MAX_ZOOM}
              step={0.01}
              value={zoom}
              onValueChange={handleSliderChange}
            />
          </Field>
        </div>
      </Body>
      <Footer>
        <Button variant="outline" onClick={close} disabled={mutation.isPending}>
          Cancel
        </Button>
        <Button onClick={handleSave} disabled={!area} loading={mutation.isPending} loadingText="Saving...">
          Save
        </Button>
      </Footer>
    </>
  );
}
