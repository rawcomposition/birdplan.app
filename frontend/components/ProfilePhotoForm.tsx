import React from "react";
import toast from "react-hot-toast";
import { User } from "@birdplan/shared";
import Avatar from "components/Avatar";
import { Button } from "components/ui/button";
import useProfilePhotoMutation from "hooks/useProfilePhotoMutation";
import { avatarFromUser } from "lib/avatar";
import { decodeImage } from "lib/image";
import { useModal } from "stores/modals";

type Props = {
  user: User;
};

export default function ProfilePhotoForm({ user }: Props) {
  const fileRef = React.useRef<HTMLInputElement>(null);
  const { open } = useModal();
  const removeMutation = useProfilePhotoMutation("DELETE", "Photo removed");

  const handleFileChange = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    e.target.value = "";
    if (!file) return;
    try {
      open("cropPhoto", { image: await decodeImage(file) });
    } catch (error) {
      console.error(error);
      toast.error("That image format isn't supported. Try a JPEG or PNG.");
    }
  };

  return (
    <div className="flex items-center gap-4">
      <Avatar user={avatarFromUser(user)} size={64} />
      <input ref={fileRef} type="file" accept="image/*" className="hidden" onChange={handleFileChange} />
      <div className="flex flex-wrap items-center gap-2">
        <Button
          variant="outline"
          size="sm"
          onClick={() => fileRef.current?.click()}
          disabled={removeMutation.isPending}
        >
          {user.photoUrl ? "Change photo" : "Upload photo"}
        </Button>
        {user.photoUrl && (
          <Button
            variant="outline-destructive"
            size="sm"
            onClick={() => removeMutation.mutate()}
            loading={removeMutation.isPending}
            loadingText="Removing..."
          >
            Remove
          </Button>
        )}
      </div>
    </div>
  );
}
