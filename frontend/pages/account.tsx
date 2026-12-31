import React from "react";
import DashboardPage from "components/DashboardPage";
import { useUser } from "hooks/useUser";
import { useModal } from "stores/modals";
import Icon from "components/Icon";
import Avatar from "components/Avatar";
import { avatarFromUser } from "lib/avatar";
import { Button } from "components/ui/button";
import { IconNameT } from "lib/icons";
import EmailChangeForm from "components/EmailChangeForm";
import NameForm from "components/NameForm";
import Field from "components/Field";
import LoadingState from "components/LoadingState";
import { Tabs, TabsList, TabsTrigger, TabsContent } from "components/ui/tabs";

type TabItem = {
  id: string;
  icon: IconNameT;
  label: string;
};

const tabs: TabItem[] = [
  { id: "profile", icon: "user", label: "Profile" },
  { id: "email", icon: "envelope", label: "Email" },
  { id: "delete", icon: "warning", label: "Delete Account" },
];

export default function Account() {
  const { user, loading } = useUser();
  const { open } = useModal();

  if (loading) return <LoadingState />;
  if (!user) return null;

  return (
    <DashboardPage
      documentTitle="My Account | BirdPlan.app"
      maxWidth="4xl"
      back={{ to: "/trips", label: "Back to trips" }}
      title="My Account"
      icon="user"
      iconClassName="text-secondary-foreground"
    >
      <Tabs defaultValue="profile" orientation="vertical" className="flex flex-col md:flex-row">
          <TabsList variant="pills" className="w-full md:w-64 flex-wrap md:flex-col gap-1 p-4 pl-0 mt-3">
            {tabs.map((tab) => (
              <TabsTrigger key={tab.id} value={tab.id} className="sm:w-full">
                <Icon name={tab.icon} className="w-5 h-5" />
                <span>{tab.label}</span>
              </TabsTrigger>
            ))}
          </TabsList>

          <div className="flex-1 p-4 md:p-8 bg-card shadow-sm rounded-lg sm:min-h-[400px] mb-4">
            <TabsContent value="profile">
              <h2 className="text-xl font-medium text-foreground mb-6">Profile</h2>
              <div className="flex flex-col gap-6 mb-2">
                <div className="flex items-center gap-4">
                  <Avatar user={avatarFromUser(user)} size={64} />
                  {!user.photoUrl && (
                    <div className="text-sm">
                      <p className="text-secondary-foreground">
                        Add or change your photo on Gravatar, using your account email.
                      </p>
                      <Button variant="link" href="https://gravatar.com" target="_blank" rel="noreferrer">
                        Open Gravatar
                      </Button>
                    </div>
                  )}
                </div>
                <NameForm currentName={user.name || ""} />
              </div>
            </TabsContent>

            <TabsContent value="email" className="max-w-md">
              <h2 className="text-xl font-medium text-foreground mb-6">Email</h2>
              {user.email && (
                <Field label="Current Email" className="mb-6" isGroup>
                  <p className="text-sm text-foreground break-all">{user.email}</p>
                </Field>
              )}
              <EmailChangeForm currentEmail={user.email || ""} />
            </TabsContent>

            <TabsContent value="delete">
              <h2 className="text-xl font-medium text-foreground mb-6">Delete Account</h2>

              <div className="rounded-lg border border-destructive/20 bg-destructive/5 p-4">
                <p className="mb-4 text-sm text-destructive">
                  Permanently delete your account and all associated data. This action cannot be undone.
                </p>
                <Button variant="danger" onClick={() => open("deleteAccount")}>
                  Delete Account
                </Button>
              </div>
            </TabsContent>
          </div>
        </Tabs>
    </DashboardPage>
  );
}
