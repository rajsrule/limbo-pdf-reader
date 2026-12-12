import {
  forwardRef,
  useEffect,
  useId,
  useImperativeHandle,
  useRef,
  useState,
  type ComponentProps,
} from "react";
import { invoke } from "@tauri-apps/api/core";
import Markdown from "react-markdown";
import { Reader } from "./Reader";
import { Icon, ToolButton } from "./Icon";
import {
  desktop,
  externalLink,
  locateLibreOffice,
  prepareOffice,
  readLocal,
  writeState,
} from "./platform";
import type { ReaderHandle } from "./types";

type Props = ComponentProps<typeof Reader>;
const releases = "https://github.com/rajsrule/limbo-pdf-reader/releases/latest";

export const OfficeReader = forwardRef<ReaderHandle, Props>(
  function OfficeReader(props, ref) {
    const { tab, onError, onReady } = props;
    const [preview, setPreview] = useState<number>();
    const [error, setError] = useState("");
    const [attempt, retry] = useState(0);
    const [busy, setBusy] = useState(true);
    const inner = useRef<ReaderHandle | null>(null);
    useImperativeHandle(ref, () => ({
      state: () => inner.current?.state() || tab.state,
      flush: () => inner.current?.flush() || Promise.resolve(),
      navigate: (page) => inner.current?.navigate?.(page),
      search: (query) => inner.current?.search?.(query),
      export: async () => {
        await inner.current?.export?.();
      },
      print: async () => {
        await inner.current?.print?.();
      },
      previewOriginal: (active) => inner.current?.previewOriginal?.(active),
      bookmark: () => inner.current?.bookmark?.(),
    }));
    useEffect(() => {
      onReady();
      if (!desktop) {
        setBusy(false);
        setError("Open this Office document in the Windows app.");
        return;
      }
      let current = true;
      setError("");
      setBusy(true);
      void prepareOffice(tab.info.id)
        .then((size) => {
          if (current) setPreview(size);
        })
        .catch((failure) => {
          if (current) setError(String(failure));
        })
        .finally(() => {
          if (current) setBusy(false);
        });
      return () => {
        current = false;
      };
    }, [attempt, tab.info.id]);
    if (preview !== undefined)
      return <Reader {...props} ref={inner} officePreview={preview} />;
    const locate = async () => {
      if (await locateLibreOffice()) retry((value) => value + 1);
    };
    return (
      <div className="local-preview preview-message">
        {busy ? (
          <>
            <span className="spinner" /> <p>Preparing Office preview…</p>
            <button
              onClick={() =>
                void invoke("cancel_office", { id: tab.info.id }).catch(onError)
              }
            >
              Cancel
            </button>
          </>
        ) : (
          <>
            <Icon name="file" size={28} />
            <p role="status">{error}</p>
            {desktop && (
              <div className="preview-actions">
                {error.includes("Office converter is missing") && (
                  <>
                    <button
                      onClick={() => void externalLink(releases).catch(onError)}
                    >
                      Get Limbo Full
                    </button>
                    <button
                      onClick={() =>
                        void externalLink(
                          "https://www.libreoffice.org/download/",
                        ).catch(onError)
                      }
                    >
                      Get LibreOffice
                    </button>
                    <button onClick={() => void locate().catch(onError)}>
                      Locate LibreOffice
                    </button>
                  </>
                )}
                <button onClick={() => retry((value) => value + 1)}>
                  Retry
                </button>
              </div>
            )}
          </>
        )}
      </div>
    );
  },
);

const imageTypes: Record<string, string> = {
  png: "image/png",
  jpg: "image/jpeg",
  jpeg: "image/jpeg",
  gif: "image/gif",
  webp: "image/webp",
  bmp: "image/bmp",
};

function decodeText(data: Uint8Array) {
  if (data[0] === 0xff && data[1] === 0xfe)
    return new TextDecoder("utf-16le").decode(data);
  if (data[0] === 0xfe && data[1] === 0xff)
    return new TextDecoder("utf-16be").decode(data);
  try {
    return new TextDecoder("utf-8", { fatal: true }).decode(data);
  } catch {
    return new TextDecoder("windows-1252").decode(data);
  }
}

export const LocalReader = forwardRef<ReaderHandle, Props>(function LocalReader(
  { tab, onState, onError, onReady },
  ref,
) {
  const image = tab.info.kind === "image";
  const state = useRef(tab.state);
  const [reading, setReading] = useState(state.current);
  const [data, setData] = useState<string>();
  const [error, setError] = useState("");
  const [search, setSearch] = useState(false);
  const [query, setQuery] = useState("");
  const [index, setIndex] = useState(0);
  const [matchCount, setMatchCount] = useState(0);
  const [ranges, setRanges] = useState<Range[]>([]);
  const [dimensions, setDimensions] = useState<[number, number]>([1, 1]);
  const [viewport, setViewport] = useState<[number, number]>([1, 1]);
  const body = useRef<HTMLDivElement>(null);
  const content = useRef<HTMLElement>(null);
  const find = useRef<HTMLInputElement>(null);
  const marker = useId().replaceAll(/[^a-zA-Z\d]/g, "");

  const update = (patch: Partial<typeof reading>) => {
    state.current = { ...state.current, ...patch };
    setReading(state.current);
    onState(state.current);
  };
  const persist = () =>
    writeState(tab.info, {
      ...state.current,
      textOffset: body.current?.scrollTop,
    });
  useImperativeHandle(ref, () => ({
    state: () => ({ ...state.current, textOffset: body.current?.scrollTop }),
    flush: persist,
    search: image
      ? undefined
      : (term) => {
          setSearch(true);
          setQuery(term);
          requestAnimationFrame(() => find.current?.focus());
        },
  }));
  useEffect(() => {
    let live = true;
    let blobUrl: string | undefined;
    void readLocal(tab.info)
      .then((bytes) => {
        if (!live) return;
        if (image) {
          const type =
            imageTypes[tab.info.name.split(".").at(-1)?.toLowerCase() || ""];
          blobUrl = URL.createObjectURL(
            new Blob([bytes.slice().buffer], { type }),
          );
          setData(blobUrl);
        } else {
          setData(decodeText(bytes));
        }
      })
      .catch((problem) => {
        if (live) setError(String(problem));
      });
    onReady();
    return () => {
      live = false;
      if (blobUrl) URL.revokeObjectURL(blobUrl);
    };
  }, [tab.info.id]);
  useEffect(() => {
    if (!body.current || !image) return;
    const element = body.current;
    const observer = new ResizeObserver(() =>
      setViewport([element.clientWidth, element.clientHeight]),
    );
    observer.observe(element);
    return () => observer.disconnect();
  }, [image]);
  useEffect(() => {
    if (!image && data !== undefined && body.current)
      body.current.scrollTop = state.current.textOffset || 0;
  }, [data, image]);
  useEffect(() => {
    // Keep scroll and view preferences after an unexpected close as well.
    const timer = setInterval(() => {
      const scroll = body.current?.scrollTop;
      if (scroll !== undefined && scroll !== state.current.textOffset) {
        state.current = { ...state.current, textOffset: scroll };
        void writeState(tab.info, state.current).catch(onError);
      }
    }, 2000);
    return () => clearInterval(timer);
  }, [tab.info, onError]);

  useEffect(() => {
    if (!search || !query || !content.current) {
      setRanges([]);
      return;
    }
    const result: Range[] = [];
    const root = content.current;
    const nodes = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
    const pattern = new RegExp(
      query.replace(/[.*+?^$${}()|[\]\\]/g, "\\$&"),
      "giu",
    );
    for (
      let node = nodes.nextNode();
      node && result.length < 10000;
      node = nodes.nextNode()
    ) {
      for (const match of (node.textContent || "").matchAll(pattern)) {
        const range = document.createRange();
        range.setStart(node, match.index);
        range.setEnd(node, match.index + match[0].length);
        result.push(range);
        if (result.length >= 10000) break;
      }
    }
    setRanges(result);
  }, [search, query, data]);
  useEffect(() => {
    const range = ranges[index];
    setMatchCount(ranges.length);
    if (!range || !CSS.highlights) return;
    CSS.highlights.set(marker, new Highlight(range));
    const parent = body.current?.getBoundingClientRect();
    if (parent)
      body.current?.scrollBy({
        top: range.getBoundingClientRect().top - parent.top - parent.height / 3,
      });
    return () => {
      CSS.highlights.delete(marker);
    };
  }, [ranges, index, marker]);
  const step = (by: number) => {
    if (matchCount) setIndex((value) => (value + by + matchCount) % matchCount);
  };
  const angle = reading.rotation;
  const sideways = angle % 180 !== 0;
  const [width, height] = dimensions;
  const fit = Math.min(
    1,
    Math.max(1, viewport[0] - 28) / (sideways ? height : width),
    Math.max(1, viewport[1] - 28) / (sideways ? width : height),
  );
  const scale = reading.zoom.startsWith("page-")
    ? fit
    : Number(reading.zoom) || fit;
  return (
    <div className="local-preview">
      <style>{`::highlight(${marker}) { background: #6d759b; color: #fff; }`}</style>
      <div className="reader-toolbar">
        {image ? (
          <>
            <button onClick={() => update({ zoom: "page-fit" })}>
              Fit image
            </button>
            <ToolButton
              icon="zoom"
              label="Zoom out"
              onClick={() =>
                update({ zoom: String(Math.max(0.05, scale / 1.25)) })
              }
            />
            <span>{Math.round(scale * 100)}%</span>
            <ToolButton
              icon="zoomIn"
              label="Zoom in"
              onClick={() =>
                update({ zoom: String(Math.min(8, scale * 1.25)) })
              }
            />
            <ToolButton
              icon="rotate"
              label="Rotate clockwise"
              onClick={() => update({ rotation: (angle + 90) % 360 })}
            />
          </>
        ) : (
          <>
            <ToolButton
              icon="search"
              label="Find in text (Ctrl+F)"
              onClick={() => {
                setSearch(!search);
                requestAnimationFrame(() => find.current?.focus());
              }}
            />
            <button
              aria-pressed={reading.wrap !== false}
              onClick={() => update({ wrap: reading.wrap === false })}
            >
              Wrap text
            </button>
          </>
        )}
      </div>
      {!image && search && (
        <div className="find-bar">
          <input
            ref={find}
            aria-label="Find in text"
            value={query}
            onChange={(event) => {
              setQuery(event.target.value);
              setIndex(0);
            }}
            onKeyDown={(event) => {
              if (event.key === "Enter") step(event.shiftKey ? -1 : 1);
              if (event.key === "Escape") setSearch(false);
            }}
          />
          <span>
            {query
              ? matchCount
                ? `${index + 1} / ${matchCount}`
                : "No matches"
              : ""}
          </span>
          <ToolButton
            icon="left"
            label="Previous match"
            onClick={() => step(-1)}
          />
          <ToolButton icon="right" label="Next match" onClick={() => step(1)} />
          <ToolButton
            icon="close"
            label="Close search"
            onClick={() => setSearch(false)}
          />
        </div>
      )}
      <div ref={body} className="local-preview-body">
        {error ? (
          <p className="preview-message" role="alert">
            {error}
          </p>
        ) : data === undefined ? (
          <p className="preview-message">Opening file…</p>
        ) : image ? (
          <div
            className="image-layout"
            style={{
              width: (sideways ? height : width) * scale,
              height: (sideways ? width : height) * scale,
            }}
          >
            <img
              src={data}
              alt={tab.info.name}
              onLoad={(event) =>
                setDimensions([
                  event.currentTarget.naturalWidth,
                  event.currentTarget.naturalHeight,
                ])
              }
              onError={() => setError("This image could not be decoded.")}
              style={{
                width: width * scale,
                height: height * scale,
                transform: `translate(-50%, -50%) rotate(${angle}deg)`,
              }}
            />
          </div>
        ) : (
          <article
            ref={content}
            className={
              "local-text" + (reading.wrap === false ? " no-wrap" : "")
            }
          >
            {tab.info.kind === "markdown" ? (
              <Markdown
                skipHtml
                components={{
                  img: ({ alt }) => (
                    <span>{alt ? `[Image: ${alt}]` : "[Image]"}</span>
                  ),
                  a: ({ href, children }) => (
                    <a
                      href={href}
                      onClick={(event) => {
                        event.preventDefault();
                        if (href) void externalLink(href).catch(onError);
                      }}
                    >
                      {children}
                    </a>
                  ),
                }}
              >
                {data}
              </Markdown>
            ) : (
              <pre>{data}</pre>
            )}
          </article>
        )}
      </div>
    </div>
  );
});
