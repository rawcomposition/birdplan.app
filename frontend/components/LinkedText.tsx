import React from "react";

const URL_REGEX = /(?:https?:\/\/|www\.)[\p{L}\p{N}][^\s<>"]*/giu;

const count = (text: string, char: string) => text.split(char).length - 1;

const trimTrailingPunctuation = (url: string): string => {
  const hasUnmatchedParen = url.endsWith(")") && count(url, ")") > count(url, "(");
  return hasUnmatchedParen || /[.,;:!?'*\]’”]$/.test(url) ? trimTrailingPunctuation(url.slice(0, -1)) : url;
};

type Props = {
  text: string;
};

export default function LinkedText({ text }: Props) {
  const nodes: React.ReactNode[] = [];
  let lastIndex = 0;

  for (const match of text.matchAll(URL_REGEX)) {
    const url = trimTrailingPunctuation(match[0]);
    nodes.push(
      text.slice(lastIndex, match.index),
      <a
        key={match.index}
        href={/^https?:/i.test(url) ? url : `https://${url}`}
        target="_blank"
        rel="noreferrer"
        className="hover:underline"
      >
        {url}
      </a>
    );
    lastIndex = match.index + url.length;
  }

  return (
    <>
      {nodes}
      {text.slice(lastIndex)}
    </>
  );
}
