import React, { useState } from "react";
import { useNavigate } from "react-router-dom";
import { useQueryClient } from "@tanstack/react-query";
import { Header, Body, Footer } from "components/Modal";
import { useModal } from "stores/modals";
import useMutation from "hooks/useMutation";
import toast from "react-hot-toast";
import { Button } from "components/ui/button";
import { Input } from "components/ui/input";
import { teardownSession } from "lib/logout";

export default function DeleteAccount() {
  const [confirmInput, setConfirmInput] = useState("");
  const navigate = useNavigate();
  const { close } = useModal();
  const queryClient = useQueryClient();

  const CONFIRM_TEXT = "DELETE";
  const isConfirmed = confirmInput === CONFIRM_TEXT;

  const deleteAccountMutation = useMutation({
    url: "/account",
    method: "DELETE",
    onSuccess: async () => {
      close();
      await teardownSession(queryClient);
      toast.success("Your account has been deleted");
      navigate("/");
    },
  });

  const isDeleting = deleteAccountMutation.isPending;

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    if (!isConfirmed) return;
    deleteAccountMutation.mutate(undefined);
  };

  return (
    <form onSubmit={handleSubmit} className="flex min-h-0 flex-col">
      <Header>Delete Account</Header>
      <Body className="min-h-0">
        <div className="py-2">
          <p className="mb-4">Are you sure you want to delete your account? This will permanently remove:</p>
          <ul className="list-disc pl-5 mb-6">
            <li>Your profile information</li>
            <li>All trips you&apos;ve created</li>
            <li>All trip and user related data</li>
          </ul>

          <div className="mb-4">
            <p className="mb-2 font-semibold text-destructive">This action cannot be undone.</p>
            <p className="mb-4">
              To confirm, please type <strong>{CONFIRM_TEXT}</strong> in the box below:
            </p>

            <Input
              size="sm"
              type="text"
              aria-label={`Type ${CONFIRM_TEXT} to confirm`}
              autoComplete="off"
              value={confirmInput}
              onChange={(e: React.ChangeEvent<HTMLInputElement>) => setConfirmInput(e.target.value)}
              placeholder={`Type ${CONFIRM_TEXT} to confirm`}
              disabled={isDeleting}
            />
          </div>
        </div>
      </Body>
      <Footer align="between">
        <Button type="button" onClick={close} disabled={isDeleting} variant="outline">
          Cancel
        </Button>
        <Button
          type="submit"
          variant="danger"
          loading={isDeleting}
          loadingText="Deleting..."
          disabled={!isConfirmed}
        >
          Delete Account Permanently
        </Button>
      </Footer>
    </form>
  );
}
