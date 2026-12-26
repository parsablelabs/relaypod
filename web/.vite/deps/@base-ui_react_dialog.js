import {
  require_jsx_runtime
} from "./chunk-RIZGZYXW.js";
import {
  require_react_dom
} from "./chunk-DW2F4TLB.js";
import {
  require_react
} from "./chunk-IM2B77FX.js";
import {
  __commonJS,
  __export,
  __publicField,
  __toESM
} from "./chunk-DP4XHQAG.js";

// node_modules/.pnpm/use-sync-external-store@1.7.0_react@19.3.1/node_modules/use-sync-external-store/cjs/use-sync-external-store-shim.development.js
var require_use_sync_external_store_shim_development = __commonJS({
  "node_modules/.pnpm/use-sync-external-store@1.7.0_react@19.3.1/node_modules/use-sync-external-store/cjs/use-sync-external-store-shim.development.js"(exports) {
    "use strict";
    (function() {
      function is(x, y) {
        return x === y && (0 !== x || 1 / x === 1 / y) || x !== x && y !== y;
      }
      function useSyncExternalStore$2(subscribe, getSnapshot) {
        didWarnOld18Alpha || void 0 === React50.startTransition || (didWarnOld18Alpha = true, console.error(
          "You are using an outdated, pre-release alpha of React 18 that does not support useSyncExternalStore. The use-sync-external-store shim will not work correctly. Upgrade to a newer pre-release."
        ));
        var value = getSnapshot();
        if (!didWarnUncachedGetSnapshot) {
          var cachedValue = getSnapshot();
          objectIs(value, cachedValue) || (console.error(
            "The result of getSnapshot should be cached to avoid an infinite loop"
          ), didWarnUncachedGetSnapshot = true);
        }
        cachedValue = useState8({
          inst: { value, getSnapshot }
        });
        var inst = cachedValue[0].inst, forceUpdate = cachedValue[1];
        useLayoutEffect2(
          function() {
            inst.value = value;
            inst.getSnapshot = getSnapshot;
            checkIfSnapshotChanged(inst) && forceUpdate({ inst });
          },
          [subscribe, value, getSnapshot]
        );
        useEffect9(
          function() {
            checkIfSnapshotChanged(inst) && forceUpdate({ inst });
            return subscribe(function() {
              checkIfSnapshotChanged(inst) && forceUpdate({ inst });
            });
          },
          [subscribe]
        );
        useDebugValue2(value);
        return value;
      }
      function checkIfSnapshotChanged(inst) {
        var latestGetSnapshot = inst.getSnapshot;
        inst = inst.value;
        try {
          var nextValue = latestGetSnapshot();
          return !objectIs(inst, nextValue);
        } catch (error2) {
          return true;
        }
      }
      function useSyncExternalStore$1(subscribe, getSnapshot) {
        return getSnapshot();
      }
      "undefined" !== typeof __REACT_DEVTOOLS_GLOBAL_HOOK__ && "function" === typeof __REACT_DEVTOOLS_GLOBAL_HOOK__.registerInternalModuleStart && __REACT_DEVTOOLS_GLOBAL_HOOK__.registerInternalModuleStart(Error());
      var React50 = require_react(), objectIs = "function" === typeof Object.is ? Object.is : is, useState8 = React50.useState, useEffect9 = React50.useEffect, useLayoutEffect2 = React50.useLayoutEffect, useDebugValue2 = React50.useDebugValue, didWarnOld18Alpha = false, didWarnUncachedGetSnapshot = false, shim = "undefined" === typeof window || "undefined" === typeof window.document || "undefined" === typeof window.document.createElement ? useSyncExternalStore$1 : useSyncExternalStore$2;
      exports.useSyncExternalStore = void 0 !== React50.useSyncExternalStore ? React50.useSyncExternalStore : shim;
      "undefined" !== typeof __REACT_DEVTOOLS_GLOBAL_HOOK__ && "function" === typeof __REACT_DEVTOOLS_GLOBAL_HOOK__.registerInternalModuleStop && __REACT_DEVTOOLS_GLOBAL_HOOK__.registerInternalModuleStop(Error());
    })();
  }
});

// node_modules/.pnpm/use-sync-external-store@1.7.0_react@19.3.1/node_modules/use-sync-external-store/shim/index.js
var require_shim = __commonJS({
  "node_modules/.pnpm/use-sync-external-store@1.7.0_react@19.3.1/node_modules/use-sync-external-store/shim/index.js"(exports, module) {
    "use strict";
    if (false) {
      module.exports = null;
    } else {
      module.exports = require_use_sync_external_store_shim_development();
    }
  }
});

// node_modules/.pnpm/use-sync-external-store@1.7.0_react@19.3.1/node_modules/use-sync-external-store/cjs/use-sync-external-store-shim/with-selector.development.js
var require_with_selector_development = __commonJS({
  "node_modules/.pnpm/use-sync-external-store@1.7.0_react@19.3.1/node_modules/use-sync-external-store/cjs/use-sync-external-store-shim/with-selector.development.js"(exports) {
    "use strict";
    (function() {
      function is(x, y) {
        return x === y && (0 !== x || 1 / x === 1 / y) || x !== x && y !== y;
      }
      "undefined" !== typeof __REACT_DEVTOOLS_GLOBAL_HOOK__ && "function" === typeof __REACT_DEVTOOLS_GLOBAL_HOOK__.registerInternalModuleStart && __REACT_DEVTOOLS_GLOBAL_HOOK__.registerInternalModuleStart(Error());
      var React50 = require_react(), shim = require_shim(), objectIs = "function" === typeof Object.is ? Object.is : is, useSyncExternalStore4 = shim.useSyncExternalStore, useRef16 = React50.useRef, useEffect9 = React50.useEffect, useMemo6 = React50.useMemo, useDebugValue2 = React50.useDebugValue;
      exports.useSyncExternalStoreWithSelector = function(subscribe, getSnapshot, getServerSnapshot, selector, isEqual) {
        var instRef = useRef16(null);
        if (null === instRef.current) {
          var inst = { hasValue: false, value: null };
          instRef.current = inst;
        } else inst = instRef.current;
        instRef = useMemo6(
          function() {
            function memoizedSelector(nextSnapshot) {
              if (!hasMemo) {
                hasMemo = true;
                memoizedSnapshot = nextSnapshot;
                nextSnapshot = selector(nextSnapshot);
                if (void 0 !== isEqual && inst.hasValue) {
                  var currentSelection = inst.value;
                  if (isEqual(currentSelection, nextSnapshot))
                    return memoizedSelection = currentSelection;
                }
                return memoizedSelection = nextSnapshot;
              }
              currentSelection = memoizedSelection;
              if (objectIs(memoizedSnapshot, nextSnapshot))
                return currentSelection;
              var nextSelection = selector(nextSnapshot);
              if (void 0 !== isEqual && isEqual(currentSelection, nextSelection))
                return memoizedSnapshot = nextSnapshot, currentSelection;
              memoizedSnapshot = nextSnapshot;
              return memoizedSelection = nextSelection;
            }
            var hasMemo = false, memoizedSnapshot, memoizedSelection, maybeGetServerSnapshot = void 0 === getServerSnapshot ? null : getServerSnapshot;
            return [
              function() {
                return memoizedSelector(getSnapshot());
              },
              null === maybeGetServerSnapshot ? void 0 : function() {
                return memoizedSelector(maybeGetServerSnapshot());
              }
            ];
          },
          [getSnapshot, getServerSnapshot, selector, isEqual]
        );
        var value = useSyncExternalStore4(subscribe, instRef[0], instRef[1]);
        useEffect9(
          function() {
            inst.hasValue = true;
            inst.value = value;
          },
          [value]
        );
        useDebugValue2(value);
        return value;
      };
      "undefined" !== typeof __REACT_DEVTOOLS_GLOBAL_HOOK__ && "function" === typeof __REACT_DEVTOOLS_GLOBAL_HOOK__.registerInternalModuleStop && __REACT_DEVTOOLS_GLOBAL_HOOK__.registerInternalModuleStop(Error());
    })();
  }
});

// node_modules/.pnpm/use-sync-external-store@1.7.0_react@19.3.1/node_modules/use-sync-external-store/shim/with-selector.js
var require_with_selector = __commonJS({
  "node_modules/.pnpm/use-sync-external-store@1.7.0_react@19.3.1/node_modules/use-sync-external-store/shim/with-selector.js"(exports, module) {
    "use strict";
    if (false) {
      module.exports = null;
    } else {
      module.exports = require_with_selector_development();
    }
  }
});

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/dialog/index.parts.mjs
var index_parts_exports = {};
__export(index_parts_exports, {
  Backdrop: () => DialogBackdrop,
  Close: () => DialogClose,
  Description: () => DialogDescription,
  Handle: () => DialogHandle,
  Popup: () => DialogPopup,
  Portal: () => DialogPortal,
  Root: () => DialogRoot,
  Title: () => DialogTitle,
  Trigger: () => DialogTrigger,
  Viewport: () => DialogViewport,
  createHandle: () => createDialogHandle
});

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/dialog/backdrop/DialogBackdrop.mjs
var React6 = __toESM(require_react(), 1);

// node_modules/.pnpm/@base-ui+utils@0.6.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/utils/formatErrorMessage.mjs
function createFormatErrorMessage(baseUrl, prefix) {
  return function formatErrorMessage2(code, ...args) {
    if (true) {
      const template = args[args.length - 1] ?? "";
      let index = -1;
      const message = template.replace(/%s/g, () => {
        index += 1;
        return `${args[index]}`;
      });
      return `${prefix} error #${code}: ${message}`;
    }
    const url = new URL(baseUrl);
    url.searchParams.set("code", code.toString());
    args.forEach((arg) => url.searchParams.append("args[]", arg));
    return `${prefix} error #${code}; visit ${url} for the full message.`;
  };
}
var formatErrorMessage = createFormatErrorMessage("https://base-ui.com/production-error", "Base UI");
var formatErrorMessage_default = formatErrorMessage;

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/dialog/root/DialogRootContext.mjs
var React = __toESM(require_react(), 1);
var DialogRootContext = React.createContext(void 0);
if (true) DialogRootContext.displayName = "DialogRootContext";
function useDialogRootContext(optional) {
  const store = React.useContext(DialogRootContext);
  if (!optional && store === void 0) {
    throw new Error(true ? formatErrorMessage_default(27, "DialogRootContext is missing. Dialog parts must be placed within <Dialog.Root>.") : formatErrorMessage_default(27));
  }
  return store;
}

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/internals/useRenderElement.mjs
var React5 = __toESM(require_react(), 1);

// node_modules/.pnpm/@base-ui+utils@0.6.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/utils/useRefWithInit.mjs
var React2 = __toESM(require_react(), 1);
var UNINITIALIZED = {};
function useRefWithInit(init, initArg) {
  const ref = React2.useRef(UNINITIALIZED);
  if (ref.current === UNINITIALIZED) {
    ref.current = init(initArg);
  }
  return ref;
}

// node_modules/.pnpm/@base-ui+utils@0.6.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/utils/useMergedRefs.mjs
function useMergedRefs(a, b, c, d) {
  const forkRef = useRefWithInit(createForkRef).current;
  if (didChange(forkRef, a, b, c, d)) {
    update(forkRef, [a, b, c, d]);
  }
  return forkRef.callback;
}
function useMergedRefsN(refs) {
  const forkRef = useRefWithInit(createForkRef).current;
  if (didChangeN(forkRef, refs)) {
    update(forkRef, refs);
  }
  return forkRef.callback;
}
function createForkRef() {
  return {
    callback: null,
    cleanup: null,
    refs: []
  };
}
function didChange(forkRef, a, b, c, d) {
  return forkRef.refs[0] !== a || forkRef.refs[1] !== b || forkRef.refs[2] !== c || forkRef.refs[3] !== d;
}
function didChangeN(forkRef, newRefs) {
  return forkRef.refs.length !== newRefs.length || forkRef.refs.some((ref, index) => ref !== newRefs[index]);
}
function update(forkRef, refs) {
  forkRef.refs = refs;
  if (refs.every((ref) => ref == null)) {
    forkRef.callback = null;
    return;
  }
  forkRef.callback = (instance) => {
    if (forkRef.cleanup) {
      forkRef.cleanup();
      forkRef.cleanup = null;
    }
    if (instance != null) {
      const cleanupCallbacks = Array(refs.length).fill(null);
      for (let i = 0; i < refs.length; i += 1) {
        const ref = refs[i];
        if (typeof ref === "function") {
          const refCleanup = ref(instance);
          if (typeof refCleanup === "function") {
            cleanupCallbacks[i] = refCleanup;
          }
        } else if (ref != null && typeof ref === "object") {
          ref.current = instance;
        }
      }
      forkRef.cleanup = () => {
        for (let i = 0; i < refs.length; i += 1) {
          const ref = refs[i];
          if (typeof ref === "function") {
            const cleanupCallback = cleanupCallbacks[i];
            if (typeof cleanupCallback === "function") {
              cleanupCallback();
            } else {
              void ref(null);
            }
          } else if (ref != null && typeof ref === "object") {
            ref.current = null;
          }
        }
      };
    }
  };
}

// node_modules/.pnpm/@base-ui+utils@0.6.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/utils/getReactElementRef.mjs
var React4 = __toESM(require_react(), 1);

// node_modules/.pnpm/@base-ui+utils@0.6.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/utils/reactVersion.mjs
var React3 = __toESM(require_react(), 1);
var majorVersion = parseInt(React3.version, 10);
function isReactVersionAtLeast(reactVersionToCheck) {
  return majorVersion >= reactVersionToCheck;
}

// node_modules/.pnpm/@base-ui+utils@0.6.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/utils/getReactElementRef.mjs
function getReactElementRef(element) {
  if (!React4.isValidElement(element)) {
    return null;
  }
  const reactElement = element;
  const propsWithRef = reactElement.props;
  return (isReactVersionAtLeast(19) ? propsWithRef == null ? void 0 : propsWithRef.ref : reactElement.ref) ?? null;
}

// node_modules/.pnpm/@base-ui+utils@0.6.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/utils/mergeObjects.mjs
function mergeObjects(a, b) {
  if (a && !b) {
    return a;
  }
  if (!a && b) {
    return b;
  }
  if (a || b) {
    return {
      ...a,
      ...b
    };
  }
  return void 0;
}

// node_modules/.pnpm/@base-ui+utils@0.6.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/utils/createLogOnce.mjs
var loggedMessages;
if (true) {
  loggedMessages = /* @__PURE__ */ new Set();
}
function createLogOnce(severity, prefix) {
  return function logOnce(...messages) {
    if (true) {
      const message = messages.join(" ");
      const output = prefix ? `${prefix}: ${message}` : message;
      const key = `${severity}:${output}`;
      if (!loggedMessages.has(key)) {
        loggedMessages.add(key);
        if (severity === "warn") {
          console.warn(output);
        } else {
          console.error(output);
        }
      }
    }
  };
}

// node_modules/.pnpm/@base-ui+utils@0.6.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/utils/warn.mjs
var warn = createLogOnce("warn", "Base UI");

// node_modules/.pnpm/@base-ui+utils@0.6.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/utils/empty.mjs
function NOOP() {
}
var EMPTY_ARRAY = Object.freeze([]);
var EMPTY_OBJECT = Object.freeze({});

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/internals/getStateAttributesProps.mjs
function getStateAttributesProps(state, customMapping) {
  const props = {};
  for (const key in state) {
    const value = state[key];
    if (customMapping == null ? void 0 : customMapping.hasOwnProperty(key)) {
      const customProps = customMapping[key](value);
      if (customProps != null) {
        Object.assign(props, customProps);
      }
      continue;
    }
    if (value) {
      props[`data-${key.toLowerCase()}`] = value === true ? "" : value.toString();
    }
  }
  return props;
}

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/utils/resolveClassName.mjs
function resolveClassName(className, state) {
  return typeof className === "function" ? className(state) : className;
}

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/utils/resolveStyle.mjs
function resolveStyle(style, state) {
  return typeof style === "function" ? style(state) : style;
}

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/merge-props/mergeProps.mjs
var EMPTY_PROPS = {};
function mergeProps(a, b, c, d, e) {
  if (!c && !d && !e && !a) {
    return createInitialMergedProps(b);
  }
  let merged = createInitialMergedProps(a);
  if (b) {
    merged = mergeInto(merged, b);
  }
  if (c) {
    merged = mergeInto(merged, c);
  }
  if (d) {
    merged = mergeInto(merged, d);
  }
  if (e) {
    merged = mergeInto(merged, e);
  }
  return merged;
}
function mergePropsN(props) {
  if (props.length === 0) {
    return EMPTY_PROPS;
  }
  if (props.length === 1) {
    return createInitialMergedProps(props[0]);
  }
  let merged = createInitialMergedProps(props[0]);
  for (let i = 1; i < props.length; i += 1) {
    merged = mergeInto(merged, props[i]);
  }
  return merged;
}
function createInitialMergedProps(inputProps) {
  if (isPropsGetter(inputProps)) {
    return {
      ...inputProps(EMPTY_PROPS)
    };
  }
  const copiedProps = {
    ...inputProps
  };
  for (const propName in copiedProps) {
    const propValue = copiedProps[propName];
    if (isEventHandler(propName, propValue)) {
      copiedProps[propName] = wrapEventHandler(propValue);
    }
  }
  return copiedProps;
}
function mergeInto(merged, inputProps) {
  if (isPropsGetter(inputProps)) {
    return inputProps(merged);
  }
  return mutablyMergeInto(merged, inputProps);
}
function mutablyMergeInto(mergedProps, externalProps) {
  if (!externalProps) {
    return mergedProps;
  }
  for (const propName in externalProps) {
    const externalPropValue = externalProps[propName];
    switch (propName) {
      case "style": {
        mergedProps[propName] = mergeObjects(mergedProps.style, externalPropValue);
        break;
      }
      case "className": {
        mergedProps[propName] = mergeClassNames(mergedProps.className, externalPropValue);
        break;
      }
      default: {
        if (isEventHandler(propName, externalPropValue)) {
          mergedProps[propName] = wrapEventHandler(externalPropValue, mergedProps[propName]);
        } else {
          mergedProps[propName] = externalPropValue;
        }
      }
    }
  }
  return mergedProps;
}
function isEventHandler(key, value) {
  if (!key.startsWith("on")) {
    return false;
  }
  const code = key.charCodeAt(2);
  return code >= 65 && code <= 90 && (typeof value === "function" || typeof value === "undefined");
}
function isPropsGetter(inputProps) {
  return typeof inputProps === "function";
}
function wrapEventHandler(handler, previousHandler) {
  if (!handler) {
    return previousHandler;
  }
  return (...args) => {
    const event = args[0];
    const baseUIEvent = isSyntheticEvent(event) ? makeEventPreventable(event) : null;
    const result = handler(...args);
    if (previousHandler && !(baseUIEvent == null ? void 0 : baseUIEvent.baseUIHandlerPrevented)) {
      previousHandler(...args);
    }
    return result;
  };
}
function makeEventPreventable(event) {
  event.preventBaseUIHandler = () => {
    event.baseUIHandlerPrevented = true;
  };
  return event;
}
function mergeClassNames(ourClassName, theirClassName) {
  if (theirClassName) {
    if (ourClassName) {
      return theirClassName + " " + ourClassName;
    }
    return theirClassName;
  }
  return ourClassName;
}
function isSyntheticEvent(event) {
  return event != null && typeof event === "object" && "nativeEvent" in event;
}

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/internals/useRenderElement.mjs
var import_react = __toESM(require_react(), 1);
function useRenderElement(element, componentProps, params = {}) {
  const {
    ref,
    props
  } = params;
  const state = params.state ?? EMPTY_OBJECT;
  const canUseRefs = typeof document !== "undefined";
  if (params.enabled === false) {
    if (canUseRefs) {
      void useMergedRefs(null, null);
    }
    return null;
  }
  const renderProp = unwrapLazyRenderProp(componentProps.render);
  const className = resolveClassName(componentProps.className, state);
  const style = resolveStyle(componentProps.style, state);
  const stateProps = getStateAttributesProps(state, params.stateAttributesMapping);
  const outProps = props ? {
    ...stateProps,
    ...resolveRenderFunctionProps(props)
  } : stateProps;
  if (canUseRefs) {
    outProps.ref = Array.isArray(ref) ? useMergedRefsN([outProps.ref, getReactElementRef(renderProp), ...ref]) : useMergedRefs(outProps.ref, getReactElementRef(renderProp), ref);
  }
  if (className !== void 0) {
    outProps.className = mergeClassNames(outProps.className, className);
  }
  if (style !== void 0) {
    outProps.style = mergeObjects(outProps.style, style);
  }
  return evaluateRenderProp(element, renderProp, outProps, state);
}
function resolveRenderFunctionProps(props) {
  if (Array.isArray(props)) {
    return mergePropsN(props);
  }
  return mergeProps(void 0, props);
}
var REACT_LAZY_TYPE = Symbol.for("react.lazy");
var COMPONENT_IDENTIFIER_PATTERN = /^[A-Z][A-Za-z0-9$]*$/;
var LOWERCASE_CHARACTER_PATTERN = /[a-z]/;
function unwrapLazyRenderProp(render) {
  if ((render == null ? void 0 : render.$$typeof) !== REACT_LAZY_TYPE) {
    return render;
  }
  let unwrapped;
  React5.Children.forEach(render, (child) => {
    unwrapped ?? (unwrapped = child);
  });
  return React5.isValidElement(unwrapped) ? unwrapped : render;
}
function evaluateRenderProp(element, render, props, state) {
  if (render) {
    if (typeof render === "function") {
      if (true) {
        warnIfRenderPropLooksLikeComponent(render);
      }
      return render(props, state);
    }
    const mergedProps = mergeProps(props, render.props);
    mergedProps.ref = props.ref;
    if (true) {
      if (!React5.isValidElement(render)) {
        throw new Error(["Base UI: The `render` prop was provided an invalid React element as `React.isValidElement(render)` is `false`.", "A valid React element must be provided to the `render` prop because it is cloned with props to replace the default element.", "https://base-ui.com/r/invalid-render-prop"].join("\n"));
      }
    }
    return React5.cloneElement(render, mergedProps);
  }
  return renderTag(element, props);
}
function warnIfRenderPropLooksLikeComponent(renderFn) {
  const functionName = renderFn.name;
  if (functionName.length === 0) {
    return;
  }
  if (!COMPONENT_IDENTIFIER_PATTERN.test(functionName)) {
    return;
  }
  if (!LOWERCASE_CHARACTER_PATTERN.test(functionName)) {
    return;
  }
  warn(`The \`render\` prop received a function named \`${functionName}\` that starts with an uppercase letter.`, "This usually means a React component was passed directly as `render={Component}`.", "Base UI calls `render` as a plain function, which can break the Rules of Hooks during reconciliation.", "If this is an intentional render callback, rename it to start with a lowercase letter.", "Use `render={<Component />}` or `render={(props) => <Component {...props} />}` instead.", "https://base-ui.com/r/invalid-render-prop");
}
function renderTag(Tag, props) {
  if (Tag === "button") {
    return (0, import_react.createElement)("button", {
      type: "button",
      ...props,
      key: props.key
    });
  }
  if (Tag === "img") {
    return (0, import_react.createElement)("img", {
      alt: "",
      ...props,
      key: props.key
    });
  }
  return React5.createElement(Tag, props);
}

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/internals/TransitionStatusDataAttributes.mjs
var startingStyle = "data-starting-style";
var endingStyle = "data-ending-style";

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/internals/stateAttributesMapping.mjs
var STARTING_HOOK = {
  [startingStyle]: ""
};
var ENDING_HOOK = {
  [endingStyle]: ""
};
var transitionStatusMapping = {
  transitionStatus(value) {
    if (value === "starting") {
      return STARTING_HOOK;
    }
    if (value === "ending") {
      return ENDING_HOOK;
    }
    return null;
  }
};

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/utils/popups/CommonPopupDataAttributes.mjs
var CommonPopupDataAttributes_exports = {};
__export(CommonPopupDataAttributes_exports, {
  align: () => align,
  anchorHidden: () => anchorHidden,
  closed: () => closed,
  endingStyle: () => endingStyle2,
  open: () => open,
  side: () => side,
  startingStyle: () => startingStyle2
});
var open = "data-open";
var closed = "data-closed";
var startingStyle2 = startingStyle;
var endingStyle2 = endingStyle;
var anchorHidden = "data-anchor-hidden";
var side = "data-side";
var align = "data-align";

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/utils/popups/CommonTriggerDataAttributes.mjs
var CommonTriggerDataAttributes_exports = {};
__export(CommonTriggerDataAttributes_exports, {
  popupOpen: () => popupOpen,
  pressed: () => pressed
});
var popupOpen = "data-popup-open";
var pressed = "data-pressed";

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/utils/popups/popupStateMapping.mjs
var TRIGGER_HOOK = {
  [popupOpen]: ""
};
var PRESSABLE_TRIGGER_HOOK = {
  [popupOpen]: "",
  [pressed]: ""
};
var POPUP_OPEN_HOOK = {
  [open]: ""
};
var POPUP_CLOSED_HOOK = {
  [closed]: ""
};
var ANCHOR_HIDDEN_HOOK = {
  [anchorHidden]: ""
};
var triggerOpenStateMapping = {
  open(value) {
    if (value) {
      return TRIGGER_HOOK;
    }
    return null;
  }
};
var popupStateMapping = {
  open(value) {
    if (value) {
      return POPUP_OPEN_HOOK;
    }
    return POPUP_CLOSED_HOOK;
  },
  anchorHidden(value) {
    if (value) {
      return ANCHOR_HIDDEN_HOOK;
    }
    return null;
  }
};
var popupTransitionStateMapping = {
  ...popupStateMapping,
  ...transitionStatusMapping
};

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/dialog/backdrop/DialogBackdrop.mjs
var DialogBackdrop = React6.forwardRef(function DialogBackdrop2(componentProps, forwardedRef) {
  const {
    render,
    className,
    style,
    forceRender = false,
    ...elementProps
  } = componentProps;
  const store = useDialogRootContext();
  const open5 = store.useState("open");
  const nested3 = store.useState("nested");
  const mounted = store.useState("mounted");
  const transitionStatus = store.useState("transitionStatus");
  const state = {
    open: open5,
    transitionStatus
  };
  return useRenderElement("div", componentProps, {
    state,
    ref: [store.context.backdropRef, forwardedRef],
    stateAttributesMapping: popupTransitionStateMapping,
    props: [{
      role: "presentation",
      hidden: !mounted,
      style: {
        userSelect: "none",
        WebkitUserSelect: "none"
      }
    }, elementProps],
    enabled: forceRender || !nested3
  });
});
if (true) DialogBackdrop.displayName = "DialogBackdrop";

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/dialog/close/DialogClose.mjs
var React12 = __toESM(require_react(), 1);

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/internals/use-button/useButton.mjs
var React11 = __toESM(require_react(), 1);

// node_modules/.pnpm/@floating-ui+utils@0.2.13/node_modules/@floating-ui/utils/dist/floating-ui.utils.dom.mjs
function hasWindow() {
  return typeof window !== "undefined";
}
function getNodeName(node) {
  if (isNode(node)) {
    return (node.nodeName || "").toLowerCase();
  }
  return "#document";
}
function getWindow(node) {
  var _node$ownerDocument;
  return (node == null || (_node$ownerDocument = node.ownerDocument) == null ? void 0 : _node$ownerDocument.defaultView) || window;
}
function getDocumentElement(node) {
  var _ref;
  return (_ref = (isNode(node) ? node.ownerDocument : node.document) || window.document) == null ? void 0 : _ref.documentElement;
}
function isNode(value) {
  if (!hasWindow()) {
    return false;
  }
  return value instanceof Node || value instanceof getWindow(value).Node;
}
function isElement(value) {
  if (!hasWindow()) {
    return false;
  }
  return value instanceof Element || value instanceof getWindow(value).Element;
}
function isHTMLElement(value) {
  if (!hasWindow()) {
    return false;
  }
  return value instanceof HTMLElement || value instanceof getWindow(value).HTMLElement;
}
function isShadowRoot(value) {
  if (!hasWindow() || typeof ShadowRoot === "undefined") {
    return false;
  }
  return value instanceof ShadowRoot || value instanceof getWindow(value).ShadowRoot;
}
function isOverflowElement(element) {
  const {
    overflow,
    overflowX,
    overflowY,
    display
  } = getComputedStyle(element);
  return /auto|scroll|overlay|hidden|clip/.test(overflow + overflowY + overflowX) && display !== "inline" && display !== "contents";
}
function isLastTraversableNode(node) {
  return /^(html|body|#document)$/.test(getNodeName(node));
}
function getComputedStyle(element) {
  return getWindow(element).getComputedStyle(element);
}
function getParentNode(node) {
  if (getNodeName(node) === "html") {
    return node;
  }
  const result = (
    // Step into the shadow DOM of the parent of a slotted node.
    node.assignedSlot || // DOM Element detected.
    node.parentNode || // ShadowRoot detected.
    isShadowRoot(node) && node.host || // Fallback.
    getDocumentElement(node)
  );
  return isShadowRoot(result) ? result.host : result;
}

// node_modules/.pnpm/@base-ui+utils@0.6.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/utils/safeReact.mjs
var React7 = __toESM(require_react(), 1);
var SafeReact = {
  ...React7
};

// node_modules/.pnpm/@base-ui+utils@0.6.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/utils/useStableCallback.mjs
var useInsertionEffect = SafeReact.useInsertionEffect;
var useSafeInsertionEffect = (
  // React 17 doesn't have useInsertionEffect.
  useInsertionEffect && // Preact replaces useInsertionEffect with useLayoutEffect and fires too late.
  useInsertionEffect !== SafeReact.useLayoutEffect ? useInsertionEffect : (fn) => fn()
);
function useStableCallback(callback) {
  const stable = useRefWithInit(createStableCallback).current;
  stable.next = callback;
  useSafeInsertionEffect(stable.effect);
  return stable.trampoline;
}
function createStableCallback() {
  const stable = {
    next: void 0,
    callback: assertNotCalled,
    trampoline: (...args) => {
      var _a2;
      return (_a2 = stable.callback) == null ? void 0 : _a2.call(stable, ...args);
    },
    effect: () => {
      stable.callback = stable.next;
    }
  };
  return stable;
}
function assertNotCalled() {
  if (true) {
    throw (
      /* minify-error-disabled */
      new Error("Base UI: Cannot call an event handler while rendering.")
    );
  }
}

// node_modules/.pnpm/@base-ui+utils@0.6.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/utils/error.mjs
var error = createLogOnce("error", "Base UI");

// node_modules/.pnpm/@base-ui+utils@0.6.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/utils/useIsoLayoutEffect.mjs
var React8 = __toESM(require_react(), 1);
var noop = () => {
};
var useIsoLayoutEffect = typeof document !== "undefined" ? React8.useLayoutEffect : noop;

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/internals/composite/root/CompositeRootContext.mjs
var React9 = __toESM(require_react(), 1);
var CompositeRootContext = React9.createContext(void 0);
if (true) CompositeRootContext.displayName = "CompositeRootContext";
function useCompositeRootContext(optional) {
  const context = React9.useContext(CompositeRootContext);
  if (context === void 0 && !optional) {
    throw new Error(true ? formatErrorMessage_default(16, "CompositeRootContext is missing. Composite parts must be placed within <Composite.Root>.") : formatErrorMessage_default(16));
  }
  return context;
}

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/utils/useFocusableWhenDisabled.mjs
var React10 = __toESM(require_react(), 1);

// node_modules/.pnpm/@base-ui+utils@0.6.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/utils/platform/parts.mjs
var parts_exports = {};
__export(parts_exports, {
  engine: () => engine_exports,
  env: () => env_exports,
  mediaQuery: () => media_query_exports,
  os: () => os_exports,
  screenReader: () => screen_reader_exports
});

// node_modules/.pnpm/@base-ui+utils@0.6.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/utils/platform/os.mjs
var os_exports = {};
__export(os_exports, {
  android: () => android,
  apple: () => apple,
  ios: () => ios,
  linux: () => linux,
  mac: () => mac,
  windows: () => windows
});

// node_modules/.pnpm/@base-ui+utils@0.6.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/utils/platform/shared.mjs
function readRawData() {
  if (typeof navigator === "undefined") {
    return {
      userAgent: "",
      platform: "",
      maxTouchPoints: 0
    };
  }
  if (true) {
    const uaData = navigator.userAgentData;
    if (uaData && Array.isArray(uaData.brands)) {
      return {
        userAgent: uaData.brands.map(({
          brand,
          version: version2
        }) => `${brand}/${version2}`).join(" "),
        platform: uaData.platform ?? navigator.platform ?? "",
        maxTouchPoints: navigator.maxTouchPoints ?? 0
      };
    }
  }
  return {
    userAgent: navigator.userAgent,
    platform: navigator.platform ?? "",
    maxTouchPoints: navigator.maxTouchPoints ?? 0
  };
}
var {
  userAgent,
  platform,
  maxTouchPoints
} = readRawData();
var lowerUserAgent = userAgent.toLowerCase();
var lowerPlatform = platform.toLowerCase();

// node_modules/.pnpm/@base-ui+utils@0.6.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/utils/platform/os.mjs
var ios = /^i(os$|p)/.test(lowerPlatform) || lowerPlatform === "macintel" && maxTouchPoints > 1;
var ANDROID_STRING = "android";
var android = lowerPlatform === ANDROID_STRING || lowerUserAgent.includes(ANDROID_STRING);
var mac = !ios && lowerPlatform.startsWith("mac");
var windows = lowerPlatform.startsWith("win");
var linux = !android && /^(linux|chrome os)/.test(lowerPlatform);
var apple = mac || ios;

// node_modules/.pnpm/@base-ui+utils@0.6.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/utils/platform/engine.mjs
var engine_exports = {};
__export(engine_exports, {
  blink: () => blink,
  gecko: () => gecko,
  webkit: () => webkit
});
var _a;
var webkit = typeof CSS !== "undefined" && !!((_a = CSS.supports) == null ? void 0 : _a.call(CSS, "-webkit-backdrop-filter:none"));
var gecko = !webkit && lowerUserAgent.includes("firefox");
var blink = !webkit && lowerUserAgent.includes("chrom");

// node_modules/.pnpm/@base-ui+utils@0.6.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/utils/platform/screen-reader.mjs
var screen_reader_exports = {};
__export(screen_reader_exports, {
  voiceOver: () => voiceOver
});
var voiceOver = apple;

// node_modules/.pnpm/@base-ui+utils@0.6.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/utils/platform/env.mjs
var env_exports = {};
__export(env_exports, {
  jsdom: () => jsdom
});
var jsdom = /jsdom|happydom/.test(lowerUserAgent);

// node_modules/.pnpm/@base-ui+utils@0.6.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/utils/platform/media-query.mjs
var media_query_exports = {};
__export(media_query_exports, {
  iOS: () => iOS
});
var iOS = "@supports (-webkit-touch-callout: none)";

// node_modules/.pnpm/@base-ui+utils@0.6.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/utils/owner.mjs
function ownerDocument(node) {
  return (node == null ? void 0 : node.ownerDocument) || document;
}

// node_modules/.pnpm/@base-ui+utils@0.6.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/utils/shadowDom.mjs
function activeElement(node) {
  var _a2;
  let root;
  if (isElement(node)) {
    const rootNode = node.getRootNode();
    root = isShadowRoot(rootNode) ? rootNode : ownerDocument(node);
  } else {
    root = node;
  }
  let element = root.activeElement;
  while (((_a2 = element == null ? void 0 : element.shadowRoot) == null ? void 0 : _a2.activeElement) != null) {
    element = element.shadowRoot.activeElement;
  }
  return element;
}
function contains(parent, child) {
  var _a2;
  if (!parent || !child) {
    return false;
  }
  const rootNode = (_a2 = child.getRootNode) == null ? void 0 : _a2.call(child);
  if (parent.contains(child)) {
    return true;
  }
  if (rootNode && isShadowRoot(rootNode)) {
    let next = child;
    while (next) {
      if (parent === next) {
        return true;
      }
      next = next.parentNode || next.host;
    }
  }
  return false;
}
function closest(node, selector) {
  let current = node;
  while (current) {
    if (isElement(current) && current.matches(selector)) {
      return current;
    }
    current = current.assignedSlot ?? current.parentNode ?? (isShadowRoot(current) ? current.host : null);
  }
  return null;
}
function getTarget(event) {
  if ("composedPath" in event) {
    return event.composedPath()[0] ?? event.target;
  }
  return event.target;
}

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/utils/popups/constants.mjs
var FOCUSABLE_ATTRIBUTE = "data-base-ui-focusable";
var TYPEABLE_SELECTOR = "input:not([type='hidden']):not([disabled]),[contenteditable]:not([contenteditable='false']),textarea:not([disabled])";

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/tooltip/trigger/TooltipTriggerDataAttributes.mjs
var popupOpen2 = CommonTriggerDataAttributes_exports.popupOpen;

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/utils/popups/element.mjs
function isEventTargetWithin(event, node) {
  if (node == null) {
    return false;
  }
  if ("composedPath" in event) {
    return event.composedPath().includes(node);
  }
  const eventAgain = event;
  return eventAgain.target != null && contains(node, eventAgain.target);
}
function isEventFromCurrentTarget(event) {
  return event.target === event.currentTarget || isEventTargetWithin(event.nativeEvent, event.currentTarget);
}
function isRootElement(element) {
  return element.matches("html,body");
}
function isTypeableElement(element) {
  return isHTMLElement(element) && element.matches(TYPEABLE_SELECTOR);
}
function isTypeableCombobox(element) {
  if (!element) {
    return false;
  }
  return element.getAttribute("role") === "combobox" && isTypeableElement(element);
}
function getFloatingFocusElement(positionerElement) {
  if (!positionerElement) {
    return null;
  }
  return positionerElement.hasAttribute(FOCUSABLE_ATTRIBUTE) ? positionerElement : positionerElement.querySelector(`[${FOCUSABLE_ATTRIBUTE}]`) || positionerElement;
}

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/utils/useFocusableWhenDisabled.mjs
function useFocusableWhenDisabled(parameters) {
  const {
    focusableWhenDisabled,
    disabled: disabled4,
    composite = false,
    disabledKeys = "all",
    tabIndex: tabIndexProp = 0,
    isNativeButton
  } = parameters;
  const isFocusableComposite = composite && focusableWhenDisabled !== false;
  const isNonFocusableComposite = composite && focusableWhenDisabled === false;
  const props = React10.useMemo(() => {
    const additionalProps = {
      // Tab always moves focus away. Some composites also handle navigation themselves.
      onKeyDown(event) {
        if (disabled4 && focusableWhenDisabled && event.key !== "Tab" && (disabledKeys === "all" || event.key === " " || event.key === "Enter") && isEventFromCurrentTarget(event)) {
          event.preventDefault();
        }
      }
    };
    if (!composite) {
      additionalProps.tabIndex = tabIndexProp;
      if (!isNativeButton && disabled4) {
        additionalProps.tabIndex = focusableWhenDisabled ? tabIndexProp : -1;
      }
    }
    if (isNativeButton && (focusableWhenDisabled || isFocusableComposite) || !isNativeButton && disabled4) {
      additionalProps["aria-disabled"] = disabled4;
    }
    if (isNativeButton && (!focusableWhenDisabled || isNonFocusableComposite)) {
      additionalProps.disabled = disabled4;
    }
    return additionalProps;
  }, [composite, disabled4, disabledKeys, focusableWhenDisabled, isFocusableComposite, isNonFocusableComposite, isNativeButton, tabIndexProp]);
  return {
    props
  };
}

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/utils/dispatchClickWithModifiers.mjs
function dispatchClickWithModifiers(target, sourceEvent, {
  detail = 0,
  pointerType = ""
} = {}) {
  target.dispatchEvent(new (getWindow(target)).PointerEvent("click", {
    bubbles: true,
    cancelable: true,
    composed: true,
    detail,
    pointerType,
    shiftKey: sourceEvent.shiftKey,
    ctrlKey: sourceEvent.ctrlKey,
    altKey: sourceEvent.altKey,
    metaKey: sourceEvent.metaKey
  }));
}

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/internals/use-button/useButton.mjs
function useButton(parameters = {}) {
  const {
    disabled: disabled4 = false,
    focusableWhenDisabled,
    tabIndex = 0,
    native: isNativeButton = true,
    composite: compositeProp
  } = parameters;
  const elementRef = React11.useRef(null);
  const compositeRootContext = useCompositeRootContext(true);
  const isCompositeItem = compositeProp ?? compositeRootContext !== void 0;
  const {
    props: focusableWhenDisabledProps
  } = useFocusableWhenDisabled({
    focusableWhenDisabled,
    disabledKeys: parameters.disabledKeys,
    disabled: disabled4,
    composite: isCompositeItem,
    tabIndex,
    isNativeButton
  });
  if (true) {
    React11.useEffect(() => {
      var _a2, _b, _c, _d;
      if (!elementRef.current) {
        return;
      }
      const isButtonTag = isButtonElement(elementRef.current);
      if (isNativeButton) {
        if (!isButtonTag) {
          const ownerStackMessage = ((_b = (_a2 = SafeReact).captureOwnerStack) == null ? void 0 : _b.call(_a2)) || "";
          const message = "A component that acts as a button expected a native <button> because the `nativeButton` prop is true. Rendering a non-<button> removes native button semantics, which can impact forms and accessibility. Use a real <button> in the `render` prop, or set `nativeButton` to `false`.";
          error(`${message}${ownerStackMessage}`);
        }
      } else if (isButtonTag) {
        const ownerStackMessage = ((_d = (_c = SafeReact).captureOwnerStack) == null ? void 0 : _d.call(_c)) || "";
        const message = "A component that acts as a button expected a non-<button> because the `nativeButton` prop is false. Rendering a <button> keeps native behavior while Base UI applies non-native attributes and handlers, which can add unintended extra attributes (such as `role` or `aria-disabled`). Use a non-<button> in the `render` prop, or set `nativeButton` to `true`.";
        error(`${message}${ownerStackMessage}`);
      }
    }, [isNativeButton]);
  }
  const updateDisabled = React11.useCallback(() => {
    const element = elementRef.current;
    if (!isButtonElement(element)) {
      return;
    }
    if (isCompositeItem && disabled4 && focusableWhenDisabledProps.disabled === void 0 && element.disabled) {
      element.disabled = false;
    }
  }, [disabled4, focusableWhenDisabledProps.disabled, isCompositeItem]);
  useIsoLayoutEffect(updateDisabled, [updateDisabled]);
  const getButtonProps = React11.useCallback((externalProps = {}) => {
    const {
      onClick: externalOnClick,
      onMouseDown: externalOnMouseDown,
      onKeyUp: externalOnKeyUp,
      onKeyDown: externalOnKeyDown,
      onPointerDown: externalOnPointerDown,
      ...otherExternalProps
    } = externalProps;
    return mergeProps({
      onClick(event) {
        if (disabled4) {
          if (isEventFromCurrentTarget(event)) {
            event.preventDefault();
          }
          return;
        }
        externalOnClick == null ? void 0 : externalOnClick(event);
      },
      onMouseDown(event) {
        if (!disabled4) {
          externalOnMouseDown == null ? void 0 : externalOnMouseDown(event);
        }
      },
      onKeyDown(event) {
        if (disabled4) {
          return;
        }
        makeEventPreventable(event);
        externalOnKeyDown == null ? void 0 : externalOnKeyDown(event);
        if (event.baseUIHandlerPrevented) {
          return;
        }
        const isCurrentTarget = event.target === event.currentTarget;
        const currentTarget = event.currentTarget;
        const isButton = isButtonElement(currentTarget);
        const isLink = !isNativeButton && isValidLinkElement(currentTarget);
        const isEnterKey = event.key === "Enter";
        const isSpaceKey = event.key === " ";
        const role = currentTarget.getAttribute("role");
        const isTextNavigationRole = (role == null ? void 0 : role.startsWith("menuitem")) || role === "option" || role === "gridcell";
        if (isCurrentTarget && isCompositeItem && isSpaceKey) {
          if (event.defaultPrevented && isTextNavigationRole) {
            return;
          }
          event.preventDefault();
          if (!isNativeButton || isButton) {
            event.preventBaseUIHandler();
            dispatchClickWithModifiers(currentTarget, event);
          }
          return;
        }
        if (isNativeButton || !isCurrentTarget || isLink || !isSpaceKey && !isEnterKey) {
          if (isCurrentTarget && isLink && isSpaceKey) {
            event.preventDefault();
          }
          return;
        }
        if (event.defaultPrevented) {
          return;
        }
        event.preventDefault();
        if (isEnterKey) {
          event.preventBaseUIHandler();
          dispatchClickWithModifiers(currentTarget, event);
        }
      },
      onKeyUp(event) {
        if (disabled4) {
          return;
        }
        makeEventPreventable(event);
        externalOnKeyUp == null ? void 0 : externalOnKeyUp(event);
        if (event.target === event.currentTarget && isNativeButton && isCompositeItem && isButtonElement(event.currentTarget) && event.key === " ") {
          event.preventDefault();
          return;
        }
        if (event.baseUIHandlerPrevented) {
          return;
        }
        if (event.target === event.currentTarget && !isNativeButton && !isCompositeItem && !event.defaultPrevented && event.key === " ") {
          event.preventBaseUIHandler();
          dispatchClickWithModifiers(event.currentTarget, event);
        }
      },
      onPointerDown(event) {
        if (disabled4) {
          if (isEventFromCurrentTarget(event)) {
            event.preventDefault();
          }
          return;
        }
        externalOnPointerDown == null ? void 0 : externalOnPointerDown(event);
      }
    }, isNativeButton ? {
      type: "button"
    } : {
      role: "button"
    }, focusableWhenDisabledProps, otherExternalProps);
  }, [disabled4, focusableWhenDisabledProps, isCompositeItem, isNativeButton]);
  const buttonRef = useStableCallback((element) => {
    elementRef.current = element;
    updateDisabled();
  });
  return {
    getButtonProps,
    buttonRef
  };
}
function isButtonElement(elem) {
  return isHTMLElement(elem) && elem.tagName === "BUTTON";
}
function isValidLinkElement(elem) {
  return isHTMLElement(elem) && elem.tagName === "A" && Boolean(elem.href);
}

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/internals/createBaseUIEventDetails.mjs
function createChangeEventDetails(reason, event, trigger, customProperties) {
  let canceled = false;
  let allowPropagation = false;
  const custom = customProperties ?? EMPTY_OBJECT;
  const details = {
    reason,
    event: event ?? new Event("base-ui"),
    cancel() {
      canceled = true;
    },
    allowPropagation() {
      allowPropagation = true;
    },
    get isCanceled() {
      return canceled;
    },
    get isPropagationAllowed() {
      return allowPropagation;
    },
    trigger,
    ...custom
  };
  return details;
}

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/internals/reason-parts.mjs
var reason_parts_exports = {};
__export(reason_parts_exports, {
  cancelOpen: () => cancelOpen,
  chipRemovePress: () => chipRemovePress,
  clearPress: () => clearPress,
  closePress: () => closePress,
  closeWatcher: () => closeWatcher,
  decrementPress: () => decrementPress,
  disabled: () => disabled,
  drag: () => drag,
  escapeKey: () => escapeKey,
  focusOut: () => focusOut,
  formReset: () => formReset,
  formSubmit: () => formSubmit,
  imperativeAction: () => imperativeAction,
  incrementPress: () => incrementPress,
  initial: () => initial,
  inputBlur: () => inputBlur,
  inputChange: () => inputChange,
  inputClear: () => inputClear,
  inputPaste: () => inputPaste,
  inputPress: () => inputPress,
  itemPress: () => itemPress,
  keyboard: () => keyboard,
  linkPress: () => linkPress,
  listNavigation: () => listNavigation,
  missing: () => missing,
  none: () => none,
  outsidePress: () => outsidePress,
  pointer: () => pointer,
  popupClose: () => popupClose,
  scrub: () => scrub,
  siblingOpen: () => siblingOpen,
  swipe: () => swipe,
  trackPress: () => trackPress,
  triggerFocus: () => triggerFocus,
  triggerHover: () => triggerHover,
  triggerPress: () => triggerPress,
  wheel: () => wheel,
  windowResize: () => windowResize
});
var none = "none";
var triggerPress = "trigger-press";
var triggerHover = "trigger-hover";
var triggerFocus = "trigger-focus";
var outsidePress = "outside-press";
var itemPress = "item-press";
var closePress = "close-press";
var linkPress = "link-press";
var clearPress = "clear-press";
var chipRemovePress = "chip-remove-press";
var trackPress = "track-press";
var incrementPress = "increment-press";
var decrementPress = "decrement-press";
var inputChange = "input-change";
var inputClear = "input-clear";
var inputBlur = "input-blur";
var inputPaste = "input-paste";
var inputPress = "input-press";
var focusOut = "focus-out";
var escapeKey = "escape-key";
var closeWatcher = "close-watcher";
var listNavigation = "list-navigation";
var keyboard = "keyboard";
var pointer = "pointer";
var drag = "drag";
var wheel = "wheel";
var scrub = "scrub";
var popupClose = "popup-close";
var cancelOpen = "cancel-open";
var siblingOpen = "sibling-open";
var disabled = "disabled";
var missing = "missing";
var initial = "initial";
var imperativeAction = "imperative-action";
var formReset = "form-reset";
var formSubmit = "form-submit";
var swipe = "swipe";
var windowResize = "window-resize";

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/dialog/close/DialogClose.mjs
var DialogClose = React12.forwardRef(function DialogClose2(componentProps, forwardedRef) {
  const {
    render,
    className,
    style,
    disabled: disabled4 = false,
    nativeButton = true,
    ...elementProps
  } = componentProps;
  const store = useDialogRootContext();
  const open5 = store.useState("open");
  const {
    getButtonProps,
    buttonRef
  } = useButton({
    disabled: disabled4,
    native: nativeButton
  });
  const state = {
    disabled: disabled4
  };
  function handleClick(event) {
    if (open5) {
      store.setOpen(false, createChangeEventDetails(reason_parts_exports.closePress, event.nativeEvent));
    }
  }
  return useRenderElement("button", componentProps, {
    state,
    ref: [forwardedRef, buttonRef],
    props: [{
      onClick: handleClick
    }, elementProps, getButtonProps]
  });
});
if (true) DialogClose.displayName = "DialogClose";

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/dialog/description/DialogDescription.mjs
var React16 = __toESM(require_react(), 1);

// node_modules/.pnpm/@base-ui+utils@0.6.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/utils/useId.mjs
var React14 = __toESM(require_react(), 1);

// node_modules/.pnpm/@base-ui+utils@0.6.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/utils/useForcedRerendering.mjs
var React13 = __toESM(require_react(), 1);
function useForcedRerendering() {
  return React13.useReducer(increment, 0)[1];
}
function increment(count) {
  return count + 1;
}

// node_modules/.pnpm/@base-ui+utils@0.6.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/utils/useId.mjs
var globalId = 0;
function useGlobalId(idOverride, prefix = "base-ui") {
  const defaultId = React14.useRef(void 0);
  const forceRerender = useForcedRerendering();
  const id = idOverride ?? defaultId.current;
  React14.useEffect(() => {
    if (defaultId.current == null) {
      globalId += 1;
      defaultId.current = `${prefix}-${globalId}`;
      if (idOverride == null) {
        forceRerender();
      }
    }
  }, [idOverride, prefix, forceRerender]);
  return id;
}
var maybeReactUseId = SafeReact.useId;
function useId(idOverride, prefix) {
  if (maybeReactUseId !== void 0) {
    const reactId = maybeReactUseId();
    return idOverride ?? (prefix ? `${prefix}-${reactId}` : reactId);
  }
  return useGlobalId(idOverride, prefix);
}

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/internals/useBaseUiId.mjs
function useBaseUiId(idOverride) {
  return useId(idOverride, "base-ui");
}

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/internals/resolveRenderedId.mjs
var React15 = __toESM(require_react(), 1);
function resolveRenderedId(props, fallbackId) {
  const render = unwrapLazyRenderProp(props.render);
  if (React15.isValidElement(render)) {
    const renderProps = render.props;
    if (Object.hasOwn(renderProps, "id")) {
      return renderProps.id ?? "";
    }
  }
  return props.id ?? fallbackId;
}

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/utils/useRegisteredLabelId.mjs
function useRegisteredLabelId(props, setLabelId) {
  const defaultId = useBaseUiId(props.id);
  const id = resolveRenderedId(props, defaultId) || void 0;
  useIsoLayoutEffect(() => {
    if (id === void 0) {
      return void 0;
    }
    setLabelId(id);
    return () => {
      setLabelId((currentId) => currentId === id ? void 0 : currentId);
    };
  }, [id, setLabelId]);
  return id;
}

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/utils/useStoreIdSetter.mjs
function useStoreIdSetter(store, key) {
  return useStableCallback((action) => {
    const id = typeof action === "function" ? action(store.state[key]) : action;
    store.set(key, id);
  });
}

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/dialog/description/DialogDescription.mjs
var DialogDescription = React16.forwardRef(function DialogDescription2(componentProps, forwardedRef) {
  const {
    render,
    className,
    style,
    id: idProp,
    ...elementProps
  } = componentProps;
  const store = useDialogRootContext();
  const setDescriptionId = useStoreIdSetter(store, "descriptionElementId");
  const id = useRegisteredLabelId(componentProps, setDescriptionId);
  return useRenderElement("p", componentProps, {
    ref: forwardedRef,
    props: [{
      id
    }, elementProps]
  });
});
if (true) DialogDescription.displayName = "DialogDescription";

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/dialog/popup/DialogPopup.mjs
var React26 = __toESM(require_react(), 1);

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/utils/popups/focus/FloatingFocusManager.mjs
var React20 = __toESM(require_react(), 1);

// node_modules/.pnpm/@base-ui+utils@0.6.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/utils/addEventListener.mjs
function addEventListener(target, type, listener, options) {
  target.addEventListener(type, listener, options);
  return () => {
    target.removeEventListener(type, listener, options);
  };
}

// node_modules/.pnpm/@base-ui+utils@0.6.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/utils/mergeCleanups.mjs
function mergeCleanups(...cleanups) {
  return () => {
    for (let i = 0; i < cleanups.length; i += 1) {
      const cleanup = cleanups[i];
      if (cleanup) {
        cleanup();
      }
    }
  };
}

// node_modules/.pnpm/@base-ui+utils@0.6.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/utils/useValueAsRef.mjs
function useValueAsRef(value) {
  const latest = useRefWithInit(createLatestRef, value).current;
  latest.next = value;
  useIsoLayoutEffect(latest.effect);
  return latest;
}
function createLatestRef(value) {
  const latest = {
    current: value,
    next: value,
    effect: () => {
      latest.current = latest.next;
    }
  };
  return latest;
}

// node_modules/.pnpm/@base-ui+utils@0.6.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/utils/useOnMount.mjs
var React17 = __toESM(require_react(), 1);
function useOnMount(fn) {
  React17.useEffect(fn, EMPTY_ARRAY);
}

// node_modules/.pnpm/@base-ui+utils@0.6.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/utils/useTimeout.mjs
var EMPTY = 0;
var Timeout = class _Timeout {
  constructor() {
    __publicField(this, "currentId", EMPTY);
    __publicField(this, "clear", () => {
      if (this.currentId !== EMPTY) {
        clearTimeout(this.currentId);
        this.currentId = EMPTY;
      }
    });
    __publicField(this, "disposeEffect", () => {
      return this.clear;
    });
  }
  static create() {
    return new _Timeout();
  }
  /**
   * Executes `fn` after `delay`, clearing any previously scheduled call.
   */
  start(delay, fn) {
    this.clear();
    this.currentId = setTimeout(() => {
      this.currentId = EMPTY;
      fn();
    }, delay);
  }
  isStarted() {
    return this.currentId !== EMPTY;
  }
};
function useTimeout() {
  const timeout = useRefWithInit(Timeout.create).current;
  useOnMount(timeout.disposeEffect);
  return timeout;
}

// node_modules/.pnpm/@base-ui+utils@0.6.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/utils/useAnimationFrame.mjs
var EMPTY2 = null;
var LAST_RAF = globalThis.requestAnimationFrame;
var Scheduler = class {
  constructor() {
    /* This implementation uses an array as a backing data-structure for frame callbacks.
     * It allows `O(1)` callback cancelling by inserting a `null` in the array, though it
     * never calls the native `cancelAnimationFrame` if there are no frames left. This can
     * be much more efficient if there is a call pattern that alterns as
     * "request-cancel-request-cancel-…".
     * But in the case of "request-request-…-cancel-cancel-…", it leaves the final animation
     * frame to run anyway. We turn that frame into a `O(1)` no-op via `callbacksCount`. */
    __publicField(this, "callbacks", []);
    __publicField(this, "callbacksCount", 0);
    __publicField(this, "nextId", 1);
    __publicField(this, "startId", 1);
    __publicField(this, "isScheduled", false);
    __publicField(this, "tick", (timestamp) => {
      var _a2;
      this.isScheduled = false;
      const currentCallbacks = this.callbacks;
      const currentCallbacksCount = this.callbacksCount;
      this.callbacks = [];
      this.callbacksCount = 0;
      this.startId = this.nextId;
      if (currentCallbacksCount > 0) {
        for (let i = 0; i < currentCallbacks.length; i += 1) {
          (_a2 = currentCallbacks[i]) == null ? void 0 : _a2.call(currentCallbacks, timestamp);
        }
      }
    });
  }
  request(fn) {
    const id = this.nextId;
    this.nextId += 1;
    this.callbacks.push(fn);
    this.callbacksCount += 1;
    const didRAFChange = LAST_RAF !== requestAnimationFrame && (LAST_RAF = requestAnimationFrame, true);
    if (!this.isScheduled || didRAFChange) {
      requestAnimationFrame(this.tick);
      this.isScheduled = true;
    }
    return id;
  }
  cancel(id) {
    const index = id - this.startId;
    if (index < 0 || index >= this.callbacks.length) {
      return;
    }
    if (this.callbacks[index] === null) {
      return;
    }
    this.callbacks[index] = null;
    this.callbacksCount -= 1;
  }
};
var scheduler = new Scheduler();
var AnimationFrame = class _AnimationFrame {
  constructor() {
    __publicField(this, "currentId", EMPTY2);
    __publicField(this, "cancel", () => {
      if (this.currentId !== EMPTY2) {
        scheduler.cancel(this.currentId);
        this.currentId = EMPTY2;
      }
    });
    __publicField(this, "disposeEffect", () => {
      return this.cancel;
    });
  }
  static create() {
    return new _AnimationFrame();
  }
  static request(fn) {
    return scheduler.request(fn);
  }
  static cancel(id) {
    return scheduler.cancel(id);
  }
  /**
   * Executes `fn` after `delay`, clearing any previously scheduled call.
   */
  request(fn) {
    this.cancel();
    this.currentId = scheduler.request(() => {
      this.currentId = EMPTY2;
      fn();
    });
  }
};
function useAnimationFrame() {
  const timeout = useRefWithInit(AnimationFrame.create).current;
  useOnMount(timeout.disposeEffect);
  return timeout;
}

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/utils/popups/focus/FocusGuard.mjs
var React18 = __toESM(require_react(), 1);

// node_modules/.pnpm/@base-ui+utils@0.6.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/utils/visuallyHidden.mjs
var visuallyHiddenBase = {
  clipPath: "inset(50%)",
  overflow: "hidden",
  whiteSpace: "nowrap",
  border: 0,
  padding: 0,
  width: 1,
  height: 1,
  margin: -1
};
var visuallyHidden = {
  ...visuallyHiddenBase,
  position: "fixed",
  margin: 0,
  top: -1,
  left: 0
};
var visuallyHiddenInput = {
  ...visuallyHiddenBase,
  position: "absolute"
};
var visuallyHiddenInputPinned = {
  ...visuallyHidden,
  width: 0,
  height: 0,
  top: 0
};

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/utils/popups/focus/FocusGuard.mjs
var import_jsx_runtime = __toESM(require_jsx_runtime(), 1);
var FocusGuard = React18.forwardRef(function FocusGuard2(props, ref) {
  const [role, setRole] = React18.useState();
  useIsoLayoutEffect(() => {
    if (parts_exports.screenReader.voiceOver && parts_exports.engine.webkit) {
      setRole("button");
    }
  }, []);
  const restProps = {
    tabIndex: 0,
    // Role is only for VoiceOver
    role
  };
  return (0, import_jsx_runtime.jsx)("span", {
    ...props,
    ref,
    style: visuallyHidden,
    "aria-hidden": role ? void 0 : true,
    ...restProps,
    "data-base-ui-focus-guard": ""
  });
});
if (true) FocusGuard.displayName = "FocusGuard";

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/utils/popups/event.mjs
function stopEvent(event) {
  event.preventDefault();
  event.stopPropagation();
}
function isReactEvent(event) {
  return "nativeEvent" in event;
}
function isVirtualClick(event) {
  if (event.pointerType === "" && event.isTrusted) {
    return true;
  }
  if (parts_exports.os.android && event.pointerType) {
    return event.type === "click" && event.buttons === 1;
  }
  return event.detail === 0 && !event.pointerType;
}
function isVirtualPointerEvent(event) {
  if (parts_exports.env.jsdom) {
    return false;
  }
  return !parts_exports.os.android && event.width === 0 && event.height === 0 || // Chrome synthesizes a screen reader press (TalkBack, VoiceOver, NVDA) as a 1x1 mouse
  // `pointerdown` with no pressure. TalkBack can report a pressed button, while desktop
  // mouse presses can report no pressure, so only require no pressed button off Android.
  event.type === "pointerdown" && event.width === 1 && event.height === 1 && event.pressure === 0 && event.detail === 0 && event.pointerType === "mouse" && (parts_exports.os.android || event.buttons === 0) || // iOS VoiceOver returns 0.333• for width/height.
  event.width < 1 && event.height < 1 && event.pressure === 0 && event.detail === 0 && event.pointerType === "touch";
}
function isMouseLikePointerType(pointerType, strict) {
  const values = ["mouse", "pen"];
  if (!strict) {
    values.push("", void 0);
  }
  return values.includes(pointerType);
}
function isClickLikeEvent(event) {
  const type = event.type;
  return type === "click" || type === "mousedown" || type === "keydown" || type === "keyup";
}

// node_modules/.pnpm/@floating-ui+utils@0.2.13/node_modules/@floating-ui/utils/dist/floating-ui.utils.mjs
var sides = ["top", "right", "bottom", "left"];
var placements = sides.reduce((acc, side2) => acc.concat(side2, side2 + "-start", side2 + "-end"), []);

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/internals/composite/listIndex.mjs
function isHiddenByStyles(styles) {
  return styles.visibility === "hidden" || styles.visibility === "collapse";
}
function isElementVisible(element, styles = element ? getComputedStyle(element) : null) {
  if (!element || !element.isConnected || !styles || isHiddenByStyles(styles)) {
    return false;
  }
  if (typeof element.checkVisibility === "function") {
    return element.checkVisibility();
  }
  return styles.display !== "none" && styles.display !== "contents";
}

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/utils/popups/focus/tabbable.mjs
var CANDIDATE_SELECTOR = 'a[href],button,input,select,textarea,summary,details,iframe,object,embed,[tabindex],[contenteditable]:not([contenteditable="false"]),audio[controls],video[controls]';
function getParentElement(element) {
  const assignedSlot = element.assignedSlot;
  if (assignedSlot) {
    return assignedSlot;
  }
  if (element.parentElement) {
    return element.parentElement;
  }
  const rootNode = element.getRootNode();
  return isShadowRoot(rootNode) ? rootNode.host : null;
}
function getDetailsSummary(details) {
  return Array.from(details.children).find((child) => getNodeName(child) === "summary");
}
function isFocusableCandidate(element) {
  const nodeName = element ? getNodeName(element) : "";
  return element != null && element.matches(CANDIDATE_SELECTOR) && (nodeName !== "summary" || element.parentElement != null && getNodeName(element.parentElement) === "details" && getDetailsSummary(element.parentElement) === element) && (nodeName !== "details" || getDetailsSummary(element) == null) && (nodeName !== "input" || element.type !== "hidden");
}
function isFocusableElement(element) {
  if (!isFocusableCandidate(element) || !element.isConnected || element.matches(":disabled")) {
    return false;
  }
  for (let current = element; current; current = getParentElement(current)) {
    const isAncestor = current !== element;
    const isSlot = getNodeName(current) === "slot";
    if (current.hasAttribute("inert")) {
      return false;
    }
    if (isAncestor && getNodeName(current) === "details" && !current.open && !contains(getDetailsSummary(current), element) || current.hasAttribute("hidden") || !isSlot && !isVisibleInTabbableTree(current, isAncestor)) {
      return false;
    }
  }
  return true;
}
function isVisibleInTabbableTree(element, isAncestor) {
  const styles = getComputedStyle(element);
  if (!isAncestor) {
    return isElementVisible(element, styles);
  }
  return styles.display !== "none";
}
function getTabIndex(element) {
  const tabIndex = element.tabIndex;
  if (tabIndex < 0) {
    const nodeName = getNodeName(element);
    if (nodeName === "details" || nodeName === "audio" || nodeName === "video" || isHTMLElement(element) && element.isContentEditable) {
      return 0;
    }
  }
  return tabIndex;
}
function getNamedRadioInput(element) {
  if (getNodeName(element) !== "input") {
    return null;
  }
  const input = element;
  return input.type === "radio" && input.name !== "" ? input : null;
}
function isTabbableRadio(element, candidates) {
  const input = getNamedRadioInput(element);
  if (!input) {
    return true;
  }
  const checkedRadio = candidates.find((candidate) => {
    const radio = getNamedRadioInput(candidate);
    return (radio == null ? void 0 : radio.name) === input.name && radio.form === input.form && radio.checked;
  });
  if (checkedRadio) {
    return checkedRadio === input;
  }
  return candidates.find((candidate) => {
    const radio = getNamedRadioInput(candidate);
    return (radio == null ? void 0 : radio.name) === input.name && radio.form === input.form;
  }) === input;
}
function getComposedChildren(container) {
  if (isHTMLElement(container) && getNodeName(container) === "slot") {
    const assignedElements = container.assignedElements({
      flatten: true
    });
    if (assignedElements.length > 0) {
      return assignedElements;
    }
  }
  if (isHTMLElement(container) && container.shadowRoot) {
    return Array.from(container.shadowRoot.children);
  }
  return Array.from(container.children);
}
function appendDescendants(container, test, list) {
  getComposedChildren(container).forEach((child) => {
    if (test(child)) {
      list.push(child);
    }
    appendDescendants(child, test, list);
  });
}
function isTabbable(element) {
  return isFocusableElement(element) && getTabIndex(element) >= 0;
}
function focusable(container) {
  const candidates = [];
  appendDescendants(container, isFocusableCandidate, candidates);
  return candidates.filter(isFocusableElement);
}
function tabbable(container) {
  const candidates = focusable(container);
  return candidates.filter((element) => getTabIndex(element) >= 0 && isTabbableRadio(element, candidates));
}
function getTabbableIn(container, dir) {
  const list = tabbable(container);
  const len = list.length;
  if (len === 0) {
    return void 0;
  }
  const active = activeElement(ownerDocument(container));
  const index = list.indexOf(active);
  const nextIndex = index === -1 ? dir === 1 ? 0 : len - 1 : index + dir;
  return list[nextIndex];
}
function getNextTabbable(referenceElement) {
  return getTabbableIn(ownerDocument(referenceElement).body, 1) || referenceElement;
}
function getPreviousTabbable(referenceElement) {
  return getTabbableIn(ownerDocument(referenceElement).body, -1) || referenceElement;
}
function getTabbableNearElement(referenceElement, direction, exclude) {
  if (!referenceElement) {
    return null;
  }
  const list = [];
  appendDescendants(ownerDocument(referenceElement).body, isFocusableCandidate, list);
  const index = list.indexOf(referenceElement);
  if (index === -1) {
    return null;
  }
  const candidates = list.filter(isFocusableElement);
  for (let offset = 1; offset < list.length; offset += 1) {
    const element = list[(index + direction * offset + list.length) % list.length];
    if (!contains(exclude, element) && isTabbable(element) && isTabbableRadio(element, candidates)) {
      return element;
    }
  }
  return list[index];
}
function isOutsideEvent(event, container) {
  const containerElement = container || event.currentTarget;
  const relatedTarget = event.relatedTarget;
  return !relatedTarget || !contains(containerElement, relatedTarget);
}
function disableFocusInside(container) {
  const tabbableElements = tabbable(container);
  tabbableElements.forEach((element) => {
    element.dataset.tabindex = element.getAttribute("tabindex") || "";
    element.setAttribute("tabindex", "-1");
  });
}
function enableFocusInside(container) {
  const elements = [];
  appendDescendants(container, (element) => isHTMLElement(element) && element.matches("[data-tabindex]"), elements);
  elements.forEach((element) => {
    const tabindex = element.dataset.tabindex;
    delete element.dataset.tabindex;
    if (tabindex) {
      element.setAttribute("tabindex", tabindex);
    } else {
      element.removeAttribute("tabindex");
    }
  });
}

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/utils/popups/createAttribute.mjs
function createAttribute(name) {
  return `data-base-ui-${name}`;
}

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/utils/popups/focus/enqueueFocus.mjs
var rafId = 0;
function enqueueFocus(el, options) {
  const {
    preventScroll,
    sync,
    shouldFocus
  } = options;
  cancelAnimationFrame(rafId);
  function exec() {
    if (shouldFocus && !shouldFocus()) {
      return;
    }
    el == null ? void 0 : el.focus({
      preventScroll
    });
  }
  if (sync) {
    exec();
    return NOOP;
  }
  const currentRafId = requestAnimationFrame(exec);
  rafId = currentRafId;
  return () => {
    if (rafId === currentRafId) {
      cancelAnimationFrame(currentRafId);
      rafId = 0;
    }
  };
}

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/utils/popups/focus/markOthers.mjs
var markerName = "data-base-ui-inert";
var ariaHiddenCounterMap = /* @__PURE__ */ new WeakMap();
var uncontrolledElementsSet = /* @__PURE__ */ new WeakSet();
var markerCounterMap = /* @__PURE__ */ new WeakMap();
var lockCount = 0;
function unwrapHost(node) {
  if (!node) {
    return null;
  }
  return isShadowRoot(node) ? node.host : unwrapHost(node.parentNode);
}
var correctElements = (parent, targets) => targets.map((target) => {
  if (parent.contains(target)) {
    return target;
  }
  const correctedTarget = unwrapHost(target);
  if (parent.contains(correctedTarget)) {
    return correctedTarget;
  }
  return null;
}).filter((x) => x != null);
var buildKeepSet = (targets) => {
  const keep = /* @__PURE__ */ new Set();
  targets.forEach((target) => {
    let node = target;
    while (node && !keep.has(node)) {
      keep.add(node);
      node = node.parentNode;
    }
  });
  return keep;
};
var collectOutsideElements = (root, keepElements, stopElements) => {
  const outside = [];
  const walk = (parent) => {
    if (!parent || stopElements.has(parent)) {
      return;
    }
    Array.from(parent.children).forEach((node) => {
      if (getNodeName(node) === "script") {
        return;
      }
      if (keepElements.has(node)) {
        walk(node);
      } else {
        outside.push(node);
      }
    });
  };
  walk(root);
  return outside;
};
function markOthers(uncorrectedAvoidElements, options = {}) {
  const {
    ariaHidden = false,
    mark = true
  } = options;
  const body = ownerDocument(uncorrectedAvoidElements[0]).body;
  const avoidElements = correctElements(body, uncorrectedAvoidElements);
  const markerTargets = mark ? collectOutsideElements(body, buildKeepSet(avoidElements), new Set(avoidElements)) : [];
  const hiddenElements = [];
  const markedElements = [];
  if (ariaHidden) {
    const ariaLiveElements = correctElements(body, Array.from(body.querySelectorAll('[aria-live]:not([aria-live="off" i])')));
    const controlElements = avoidElements.concat(ariaLiveElements);
    const controlTargets = collectOutsideElements(body, buildKeepSet(controlElements), new Set(controlElements));
    controlTargets.forEach((node) => {
      const attr2 = node.getAttribute("aria-hidden");
      const alreadyHidden = attr2 !== null && attr2 !== "false";
      const counterValue = (ariaHiddenCounterMap.get(node) || 0) + 1;
      ariaHiddenCounterMap.set(node, counterValue);
      hiddenElements.push(node);
      if (counterValue === 1 && alreadyHidden) {
        uncontrolledElementsSet.add(node);
      }
      if (!alreadyHidden) {
        node.setAttribute("aria-hidden", "true");
      }
    });
  }
  markerTargets.forEach((node) => {
    const markerValue = (markerCounterMap.get(node) || 0) + 1;
    markerCounterMap.set(node, markerValue);
    markedElements.push(node);
    if (markerValue === 1) {
      node.setAttribute(markerName, "");
    }
  });
  lockCount += 1;
  return () => {
    hiddenElements.forEach((element) => {
      const counterValue = (ariaHiddenCounterMap.get(element) || 0) - 1;
      ariaHiddenCounterMap.set(element, counterValue);
      if (!counterValue) {
        if (!uncontrolledElementsSet.has(element)) {
          element.removeAttribute("aria-hidden");
        }
        uncontrolledElementsSet.delete(element);
      }
    });
    markedElements.forEach((element) => {
      const markerValue = (markerCounterMap.get(element) || 0) - 1;
      markerCounterMap.set(element, markerValue);
      if (!markerValue) {
        element.removeAttribute(markerName);
      }
    });
    lockCount -= 1;
    if (!lockCount) {
      ariaHiddenCounterMap = /* @__PURE__ */ new WeakMap();
      uncontrolledElementsSet = /* @__PURE__ */ new WeakSet();
      markerCounterMap = /* @__PURE__ */ new WeakMap();
    }
  };
}

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/utils/popups/portal/FloatingPortal.mjs
var React19 = __toESM(require_react(), 1);
var ReactDOM2 = __toESM(require_react_dom(), 1);

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/internals/constants.mjs
var CLICK_TRIGGER_IDENTIFIER = "data-base-ui-click-trigger";
var BASE_UI_SWIPE_IGNORE_ATTRIBUTE = "data-base-ui-swipe-ignore";
var LEGACY_SWIPE_IGNORE_ATTRIBUTE = "data-swipe-ignore";
var BASE_UI_SWIPE_IGNORE_SELECTOR = `[${BASE_UI_SWIPE_IGNORE_ATTRIBUTE}]`;
var LEGACY_SWIPE_IGNORE_SELECTOR = `[${LEGACY_SWIPE_IGNORE_ATTRIBUTE}]`;
var ownerVisuallyHidden = {
  clipPath: "inset(50%)",
  position: "fixed",
  top: 0,
  left: 0
};

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/internals/createFlushBeforePaint.mjs
var ReactDOM = __toESM(require_react_dom(), 1);
function createFlushBeforePaint() {
  let pendingCallbacks = null;
  return function flushBeforePaint2(fn) {
    if (!pendingCallbacks) {
      const callbacks = [];
      pendingCallbacks = callbacks;
      queueMicrotask(() => {
        pendingCallbacks = null;
        ReactDOM.flushSync(() => {
          for (const callback of callbacks) {
            callback();
          }
        });
      });
    }
    pendingCallbacks.push(fn);
  };
}

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/utils/popups/portal/FloatingPortal.mjs
var import_jsx_runtime2 = __toESM(require_jsx_runtime(), 1);
var PortalContext = React19.createContext(null);
if (true) PortalContext.displayName = "PortalContext";
var usePortalContext = () => React19.useContext(PortalContext);
var attr = createAttribute("portal");
var flushContainerUpdates = createFlushBeforePaint();
function PortalContent(props) {
  const {
    node
  } = props;
  const [staleNode] = React19.useState(node);
  return node && node !== staleNode ? ReactDOM2.createPortal(props.children, node) : null;
}
function useFloatingPortalNode(props) {
  const {
    ref,
    container: containerProp,
    componentProps,
    elementProps,
    children
  } = props;
  const uniqueId = useId();
  const portalContext = usePortalContext();
  const parentPortalNode = portalContext == null ? void 0 : portalContext.portalNode;
  const [containerElement, setContainerElement] = React19.useState(null);
  const [portalNode, setPortalNode] = React19.useState(null);
  const setPortalNodeRef = useStableCallback((node) => {
    if (node !== null) {
      setPortalNode(node);
    }
  });
  const containerRef = React19.useRef(null);
  const [containerCheck, setContainerCheck] = React19.useState(0);
  const pendingResolveRef = React19.useRef(null);
  useIsoLayoutEffect(() => {
    const resolve = pendingResolveRef.current;
    if (resolve) {
      pendingResolveRef.current = null;
      flushContainerUpdates(resolve);
    }
  }, [containerCheck]);
  useIsoLayoutEffect(() => {
    if (containerProp === null) {
      if (containerRef.current) {
        containerRef.current = null;
        setPortalNode(null);
        setContainerElement(null);
      }
      return void 0;
    }
    let cancelled = false;
    function resolveContainer() {
      if (cancelled) {
        return;
      }
      const resolvedContainer = (containerProp && (isNode(containerProp) ? containerProp : containerProp.current)) ?? parentPortalNode ?? document.body;
      if (containerRef.current !== resolvedContainer) {
        containerRef.current = resolvedContainer;
        setPortalNode(null);
        setContainerElement(resolvedContainer);
      }
    }
    if (containerProp && !isNode(containerProp) && !containerProp.current) {
      pendingResolveRef.current = resolveContainer;
      setContainerCheck((value) => value + 1);
    } else {
      resolveContainer();
    }
    return () => {
      cancelled = true;
      if (pendingResolveRef.current === resolveContainer) {
        pendingResolveRef.current = null;
      }
    };
  }, [containerProp, parentPortalNode]);
  const portalElement = useRenderElement("div", componentProps, {
    ref: [ref, setPortalNodeRef],
    props: [{
      id: uniqueId,
      [attr]: ""
    }, elementProps]
  });
  const portalProps = React19.isValidElement(portalElement) ? portalElement.props : null;
  const content = (0, import_jsx_runtime2.jsx)(PortalContent, {
    node: portalNode,
    children
  });
  let portalSubtree = null;
  if (containerElement && portalElement) {
    portalSubtree = portalProps && typeof portalElement.type === "string" && attr in portalProps ? ReactDOM2.createPortal(
      // The content is portaled from inside `portalElement`: from outside, React dispatches
      // bubbling events to the ancestors twice. It is appended, as a `render` element's own
      // children replace a `children` prop.
      React19.cloneElement(portalElement, void 0, portalProps.children, content),
      containerElement
    ) : (
      // Only a host element that received the portal props is known to render the content as
      // its child, so the content stays outside anything else.
      (0, import_jsx_runtime2.jsxs)(React19.Fragment, {
        children: [ReactDOM2.createPortal(portalElement, containerElement), content]
      })
    );
  }
  return {
    node: portalNode,
    // `id` and `render` props can override or remove the generated ID. Use the exact
    // rendered value so `aria-owns` never points at an ID absent from the DOM.
    nodeId: portalProps == null ? void 0 : portalProps.id,
    subtree: portalSubtree
  };
}
var FloatingPortal = React19.forwardRef(function FloatingPortal2(componentProps, forwardedRef) {
  const {
    render,
    className,
    style,
    children,
    container,
    portalOwnerRole,
    ...elementProps
  } = componentProps;
  const {
    node: portalNode,
    nodeId: portalNodeId,
    subtree: portalSubtree
  } = useFloatingPortalNode({
    container,
    ref: forwardedRef,
    componentProps,
    elementProps,
    children
  });
  const beforeOutsideRef = React19.useRef(null);
  const afterOutsideRef = React19.useRef(null);
  const beforeInsideRef = React19.useRef(null);
  const afterInsideRef = React19.useRef(null);
  const [focusManagerState, setFocusManagerState] = React19.useState(null);
  const focusInsideDisabledRef = React19.useRef(false);
  const modal = focusManagerState == null ? void 0 : focusManagerState.modal;
  const open5 = focusManagerState == null ? void 0 : focusManagerState.open;
  const shouldRenderGuards = !!focusManagerState && !focusManagerState.modal && focusManagerState.open && !!portalNode;
  React19.useEffect(() => {
    if (!portalNode || modal) {
      return void 0;
    }
    function onFocus(event) {
      if (!portalNode || !isOutsideEvent(event)) {
        return;
      }
      if (event.type === "focusin") {
        if (focusInsideDisabledRef.current) {
          enableFocusInside(portalNode);
          focusInsideDisabledRef.current = false;
        }
      } else if (event.relatedTarget) {
        disableFocusInside(portalNode);
        focusInsideDisabledRef.current = true;
      }
    }
    return mergeCleanups(addEventListener(portalNode, "focusin", onFocus, true), addEventListener(portalNode, "focusout", onFocus, true));
  }, [portalNode, modal]);
  useIsoLayoutEffect(() => {
    if (!portalNode || open5 !== true || !focusInsideDisabledRef.current) {
      return;
    }
    enableFocusInside(portalNode);
    focusInsideDisabledRef.current = false;
  }, [open5, portalNode]);
  const portalContextValue = React19.useMemo(() => ({
    beforeOutsideRef,
    afterOutsideRef,
    beforeInsideRef,
    afterInsideRef,
    portalNode,
    setFocusManagerState
  }), [portalNode]);
  return (0, import_jsx_runtime2.jsxs)(PortalContext.Provider, {
    value: portalContextValue,
    children: [portalSubtree, shouldRenderGuards && (0, import_jsx_runtime2.jsx)(FocusGuard, {
      "data-type": "outside",
      ref: beforeOutsideRef,
      onFocus: (event) => {
        var _a2;
        if (isOutsideEvent(event, portalNode)) {
          (_a2 = beforeInsideRef.current) == null ? void 0 : _a2.focus();
        } else {
          const domReference = focusManagerState.domReference;
          const prevTabbable = getPreviousTabbable(domReference);
          prevTabbable == null ? void 0 : prevTabbable.focus();
        }
      }
    }), shouldRenderGuards && (0, import_jsx_runtime2.jsx)("span", {
      role: portalOwnerRole,
      "aria-owns": portalNodeId,
      style: ownerVisuallyHidden
    }), shouldRenderGuards && (0, import_jsx_runtime2.jsx)(FocusGuard, {
      "data-type": "outside",
      ref: afterOutsideRef,
      onFocus: (event) => {
        var _a2;
        if (isOutsideEvent(event, portalNode)) {
          (_a2 = afterInsideRef.current) == null ? void 0 : _a2.focus();
        } else {
          const domReference = focusManagerState.domReference;
          const nextTabbable = getNextTabbable(domReference);
          nextTabbable == null ? void 0 : nextTabbable.focus();
          if (focusManagerState.closeOnFocusOut) {
            focusManagerState.onOpenChange(false, createChangeEventDetails(reason_parts_exports.focusOut, event.nativeEvent));
          }
        }
      }
    })]
  });
});
if (true) FloatingPortal.displayName = "FloatingPortal";

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/utils/resolveRef.mjs
function resolveRef(maybeRef) {
  if (maybeRef == null) {
    return maybeRef;
  }
  return "current" in maybeRef ? maybeRef.current : maybeRef;
}

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/utils/popups/focus/FloatingFocusManager.mjs
var import_jsx_runtime3 = __toESM(require_jsx_runtime(), 1);
function getEventType(event, lastInteractionType) {
  const win = getWindow(getTarget(event));
  if (event instanceof win.KeyboardEvent) {
    return "keyboard";
  }
  if (event instanceof win.FocusEvent) {
    return lastInteractionType || "keyboard";
  }
  if ("pointerType" in event) {
    return event.pointerType || (isVirtualClick(event) ? "keyboard" : lastInteractionType || "mouse");
  }
  if ("touches" in event) {
    return "touch";
  }
  if (event instanceof win.MouseEvent) {
    return lastInteractionType || (event.detail === 0 ? "keyboard" : "mouse");
  }
  return "";
}
var LIST_LIMIT = 20;
var previouslyFocusedElements = [];
function clearDisconnectedPreviouslyFocusedElements() {
  previouslyFocusedElements = previouslyFocusedElements.filter((entry) => {
    var _a2;
    return (_a2 = entry.deref()) == null ? void 0 : _a2.isConnected;
  });
}
function addPreviouslyFocusedElement(element) {
  clearDisconnectedPreviouslyFocusedElements();
  if (element && getNodeName(element) !== "body") {
    previouslyFocusedElements.push(new WeakRef(element));
    if (previouslyFocusedElements.length > LIST_LIMIT) {
      previouslyFocusedElements = previouslyFocusedElements.slice(-LIST_LIMIT);
    }
  }
}
function getPreviouslyFocusedElement(skipHidden) {
  clearDisconnectedPreviouslyFocusedElements();
  for (let i = previouslyFocusedElements.length - 1; i >= 0; i -= 1) {
    const element = previouslyFocusedElements[i].deref();
    if (!skipHidden || !closest(element, "[hidden],[data-base-ui-inert]")) {
      return element;
    }
  }
  return void 0;
}
function getFirstTabbableElement(container) {
  if (!container) {
    return null;
  }
  if (isTabbable(container)) {
    return container;
  }
  return tabbable(container)[0] || container;
}
function getLabels(element) {
  if (!element) {
    return [];
  }
  const win = getWindow(element);
  if (element instanceof win.HTMLInputElement || element instanceof win.HTMLTextAreaElement) {
    return Array.from(element.labels ?? []);
  }
  return [];
}
function handleTabIndex(floatingFocusElement) {
  var _a2;
  if (floatingFocusElement.hasAttribute("tabindex") && !floatingFocusElement.hasAttribute("data-tabindex")) {
    return;
  }
  if (!((_a2 = floatingFocusElement.getAttribute("role")) == null ? void 0 : _a2.includes("dialog"))) {
    return;
  }
  const focusableElements = focusable(floatingFocusElement);
  const tabbableContent = focusableElements.filter((element) => {
    const dataTabIndex = element.getAttribute("data-tabindex") || "";
    return isTabbable(element) || element.hasAttribute("data-tabindex") && !dataTabIndex.startsWith("-");
  });
  const tabIndex = floatingFocusElement.getAttribute("tabindex");
  if (tabbableContent.length === 0) {
    if (tabIndex !== "0") {
      floatingFocusElement.setAttribute("tabindex", "0");
      floatingFocusElement.setAttribute("data-tabindex", "0");
    }
  } else if (tabIndex !== "-1" || floatingFocusElement.hasAttribute("data-tabindex") && floatingFocusElement.getAttribute("data-tabindex") !== "-1") {
    floatingFocusElement.setAttribute("tabindex", "-1");
    floatingFocusElement.setAttribute("data-tabindex", "-1");
  }
}
function FloatingFocusManager(props) {
  const {
    store,
    children,
    disabled: disabled4 = false,
    initialFocus = true,
    returnFocus = true,
    explicitReturnFocus,
    restoreFocus = false,
    modal = true,
    closeOnFocusOut = true,
    openInteractionType = "",
    nextFocusableElement,
    previousFocusableElement,
    beforeContentFocusGuardRef,
    getInsideElements
  } = props;
  const open5 = store.useState("open");
  const domReference = store.useState("anchorElement");
  const floating = store.useState("positionerElement");
  const storeContext = store.context;
  const {
    events
  } = storeContext;
  const ignoreInitialFocus = initialFocus === false;
  const isUntrappedTypeableCombobox = isTypeableCombobox(domReference) && ignoreInitialFocus;
  const initialFocusRef = useValueAsRef(initialFocus);
  const returnFocusRef = useValueAsRef(returnFocus);
  const explicitReturnFocusRef = useValueAsRef(explicitReturnFocus);
  const openInteractionTypeRef = useValueAsRef(openInteractionType);
  const openRef = useValueAsRef(open5);
  const tree = store.useState("popupTree");
  const portalContext = usePortalContext();
  const preventReturnFocusRef = React20.useRef(false);
  const isPointerDownRef = React20.useRef(false);
  const pointerDownOutsideRef = React20.useRef(false);
  const lastFocusedTabbableRef = React20.useRef(null);
  const closeTypeRef = React20.useRef("");
  const lastInteractionTypeRef = React20.useRef("");
  const beforeGuardRef = React20.useRef(null);
  const afterGuardRef = React20.useRef(null);
  const mergedBeforeGuardRef = useMergedRefs(beforeGuardRef, beforeContentFocusGuardRef, portalContext == null ? void 0 : portalContext.beforeInsideRef);
  const mergedAfterGuardRef = useMergedRefs(afterGuardRef, portalContext == null ? void 0 : portalContext.afterInsideRef);
  const blurTimeout = useTimeout();
  const pointerDownTimeout = useTimeout();
  const restoreFocusFrame = useAnimationFrame();
  const floatingFocusElement = getFloatingFocusElement(floating);
  const getTabbableContent = useStableCallback((container = floatingFocusElement) => {
    return container ? tabbable(container) : [];
  });
  const getResolvedInsideElements = useStableCallback(() => (getInsideElements == null ? void 0 : getInsideElements().filter((element) => element != null)) ?? []);
  React20.useEffect(() => {
    if (disabled4 || !modal) {
      return void 0;
    }
    function onKeyDown(event) {
      if (event.key === "Tab") {
        if (contains(floatingFocusElement, activeElement(ownerDocument(floatingFocusElement))) && getTabbableContent().length === 0 && !isUntrappedTypeableCombobox) {
          stopEvent(event);
        }
      }
    }
    const doc = ownerDocument(floatingFocusElement);
    return addEventListener(doc, "keydown", onKeyDown);
  }, [disabled4, floatingFocusElement, modal, isUntrappedTypeableCombobox, getTabbableContent]);
  React20.useEffect(() => {
    if (disabled4 || !open5) {
      return void 0;
    }
    const doc = ownerDocument(floatingFocusElement);
    function clearPointerDownOutside() {
      pointerDownOutsideRef.current = false;
    }
    function onPointerDown(event) {
      const target = getTarget(event);
      const insideElements = getResolvedInsideElements();
      const pointerTargetInside = contains(floating, target) || contains(domReference, target) || contains(portalContext == null ? void 0 : portalContext.portalNode, target) || insideElements.some((element) => contains(element, target));
      pointerDownOutsideRef.current = !pointerTargetInside;
      lastInteractionTypeRef.current = event.pointerType || "keyboard";
      if (closest(target, `[${CLICK_TRIGGER_IDENTIFIER}]`)) {
        isPointerDownRef.current = true;
        pointerDownTimeout.start(0, () => {
          isPointerDownRef.current = false;
        });
      }
    }
    function onKeyDown() {
      lastInteractionTypeRef.current = "keyboard";
    }
    return mergeCleanups(
      addEventListener(doc, "pointerdown", onPointerDown, true),
      addEventListener(doc, "pointerup", clearPointerDownOutside, true),
      addEventListener(doc, "pointercancel", clearPointerDownOutside, true),
      addEventListener(doc, "keydown", onKeyDown, true),
      // Avoid a stale `true` leaking into the next open (e.g. keep-mounted popups)
      // if the popup dismissed between pointerdown and pointerup.
      clearPointerDownOutside
    );
  }, [disabled4, floating, domReference, floatingFocusElement, open5, portalContext, pointerDownTimeout, getResolvedInsideElements]);
  React20.useEffect(() => {
    if (disabled4 || !closeOnFocusOut) {
      return void 0;
    }
    const doc = ownerDocument(floatingFocusElement);
    const insideFocusOutEvents = /* @__PURE__ */ new WeakSet();
    function handlePointerDown() {
      isPointerDownRef.current = true;
      pointerDownTimeout.start(0, () => {
        isPointerDownRef.current = false;
      });
    }
    function handleFocusIn(event) {
      const target = getTarget(event);
      if (isTabbable(target)) {
        lastFocusedTabbableRef.current = target;
      }
    }
    function handleFocusOutside(event) {
      const relatedTarget = event.relatedTarget;
      const currentTarget = event.currentTarget;
      const target = getTarget(event);
      if (modal && relatedTarget == null && target != null && contains(floating, target)) {
        addPreviouslyFocusedElement(target);
      }
      queueMicrotask(() => {
        const nodeId = store.select("popupNodeId");
        const triggers = store.context.triggerElements;
        const insideElements = getResolvedInsideElements();
        const isRelatedFocusGuard = (relatedTarget == null ? void 0 : relatedTarget.hasAttribute(createAttribute("focus-guard"))) && [beforeGuardRef.current, afterGuardRef.current, portalContext == null ? void 0 : portalContext.beforeInsideRef.current, portalContext == null ? void 0 : portalContext.afterInsideRef.current, portalContext == null ? void 0 : portalContext.beforeOutsideRef.current, portalContext == null ? void 0 : portalContext.afterOutsideRef.current, resolveRef(previousFocusableElement), resolveRef(nextFocusableElement)].includes(relatedTarget);
        const movedToUnrelatedNode = !(contains(domReference, relatedTarget) || contains(floating, relatedTarget) || contains(relatedTarget, floating) || contains(portalContext == null ? void 0 : portalContext.portalNode, relatedTarget) || insideElements.some((element) => contains(element, relatedTarget)) || triggers.hasMatchingElement((trigger) => contains(trigger, relatedTarget)) || isRelatedFocusGuard || (tree == null ? void 0 : tree.descendantContains(
          nodeId,
          relatedTarget,
          /* includeClosed */
          false,
          /* includeTriggers */
          true
        )) || (tree == null ? void 0 : tree.ancestors(nodeId).some((node) => {
          var _a2, _b, _c;
          return [(_a2 = node.context) == null ? void 0 : _a2.elements.floating, getFloatingFocusElement((_b = node.context) == null ? void 0 : _b.elements.floating)].includes(relatedTarget) || ((_c = node.context) == null ? void 0 : _c.elements.domReference) === relatedTarget;
        })));
        if (currentTarget === domReference && floatingFocusElement) {
          handleTabIndex(floatingFocusElement);
        }
        if (restoreFocus && currentTarget !== domReference && !isElementVisible(target) && activeElement(doc) === doc.body) {
          if (isHTMLElement(floatingFocusElement)) {
            floatingFocusElement.focus();
            if (restoreFocus === "popup") {
              restoreFocusFrame.request(() => {
                const currentActiveElement = activeElement(doc);
                if (currentActiveElement == null || currentActiveElement === doc.body) {
                  floatingFocusElement.focus();
                }
              });
              return;
            }
          }
          const tabbableContent = getTabbableContent();
          const prevTabbable = lastFocusedTabbableRef.current;
          const nodeToFocus = (prevTabbable && tabbableContent.includes(prevTabbable) ? prevTabbable : null) || tabbableContent[tabbableContent.length - 1] || floatingFocusElement;
          if (isHTMLElement(nodeToFocus)) {
            nodeToFocus.focus();
          }
        }
        if (insideFocusOutEvents.has(event) || storeContext.insideReactTree) {
          storeContext.insideReactTree = false;
          return;
        }
        if ((isUntrappedTypeableCombobox || !modal) && relatedTarget && movedToUnrelatedNode && !isPointerDownRef.current && // Fix React 18 Strict Mode returnFocus due to double rendering.
        // For an "untrapped" typeable combobox (input role=combobox with
        // initialFocus=false), re-opening the popup and tabbing out should still close it even
        // when the previously focused element (e.g. the next tabbable outside the popup) is
        // focused again. Otherwise, the popup remains open on the second Tab sequence:
        // click input -> Tab (closes) -> click input -> Tab.
        // Allow closing when `isUntrappedTypeableCombobox` regardless of the previously focused element.
        (isUntrappedTypeableCombobox || relatedTarget !== getPreviouslyFocusedElement())) {
          preventReturnFocusRef.current = true;
          if (store.select("open")) {
            store.setOpen(false, createChangeEventDetails(reason_parts_exports.focusOut, event));
          }
        }
      });
    }
    function markInsideReactTree(event) {
      if (pointerDownOutsideRef.current) {
        return;
      }
      insideFocusOutEvents.add(event);
      storeContext.insideReactTree = true;
      blurTimeout.start(0, () => {
        storeContext.insideReactTree = false;
      });
    }
    const anchorElement = isHTMLElement(domReference) ? domReference : null;
    if (!floating && !anchorElement) {
      return void 0;
    }
    return mergeCleanups(anchorElement && addEventListener(anchorElement, "focusout", handleFocusOutside), anchorElement && addEventListener(anchorElement, "pointerdown", handlePointerDown), floating && addEventListener(floating, "focusin", handleFocusIn), floating && addEventListener(floating, "focusout", handleFocusOutside), floating && portalContext && addEventListener(floating, "focusout", markInsideReactTree, true));
  }, [disabled4, domReference, floating, floatingFocusElement, modal, tree, portalContext, store, closeOnFocusOut, restoreFocus, getTabbableContent, isUntrappedTypeableCombobox, storeContext, blurTimeout, pointerDownTimeout, restoreFocusFrame, nextFocusableElement, previousFocusableElement, getResolvedInsideElements]);
  React20.useEffect(() => {
    var _a2, _b, _c;
    if (disabled4 || !floating || !open5) {
      return void 0;
    }
    const portalNodes = Array.from(((_a2 = portalContext == null ? void 0 : portalContext.portalNode) == null ? void 0 : _a2.querySelectorAll(`[${createAttribute("portal")}]`)) || []);
    const rootAncestorComboboxDomReference = (_c = (_b = tree == null ? void 0 : tree.ancestors(store.select("popupNodeId")).find((node) => {
      var _a3;
      return isTypeableCombobox(((_a3 = node.context) == null ? void 0 : _a3.elements.domReference) || null);
    })) == null ? void 0 : _b.context) == null ? void 0 : _c.elements.domReference;
    const controlInsideElements = [floating, ...portalNodes, beforeGuardRef.current, afterGuardRef.current, portalContext == null ? void 0 : portalContext.beforeOutsideRef.current, portalContext == null ? void 0 : portalContext.afterOutsideRef.current, ...getResolvedInsideElements()];
    const insideElements = [
      ...controlInsideElements,
      rootAncestorComboboxDomReference,
      resolveRef(previousFocusableElement),
      resolveRef(nextFocusableElement),
      isUntrappedTypeableCombobox ? domReference : null,
      // Keep the input's `<label>`s exposed so it keeps its accessible name.
      ...isUntrappedTypeableCombobox ? getLabels(domReference) : []
    ].filter((x) => x != null);
    const ariaHiddenCleanup = markOthers(insideElements, {
      ariaHidden: modal || isUntrappedTypeableCombobox,
      mark: false
    });
    const markerInsideElements = [floating, ...portalNodes].filter((x) => x != null);
    const markerCleanup = markOthers(markerInsideElements);
    return () => {
      markerCleanup();
      ariaHiddenCleanup();
    };
  }, [open5, disabled4, domReference, floating, modal, portalContext, isUntrappedTypeableCombobox, tree, store, nextFocusableElement, previousFocusableElement, getResolvedInsideElements]);
  useIsoLayoutEffect(() => {
    if (!open5 || disabled4 || !isHTMLElement(floatingFocusElement)) {
      return;
    }
    closeTypeRef.current = "";
    lastInteractionTypeRef.current = "";
    const doc = ownerDocument(floatingFocusElement);
    const previouslyFocusedElement = activeElement(doc);
    queueMicrotask(() => {
      const initialFocusValueOrFn = initialFocusRef.current;
      const resolvedInitialFocus = typeof initialFocusValueOrFn === "function" ? initialFocusValueOrFn(openInteractionTypeRef.current || "") : initialFocusValueOrFn;
      if (resolvedInitialFocus === void 0 || resolvedInitialFocus === false) {
        return;
      }
      const focusAlreadyInsideFloatingEl = contains(floatingFocusElement, previouslyFocusedElement);
      if (focusAlreadyInsideFloatingEl) {
        return;
      }
      let focusableElements = null;
      const getDefaultFocusElement = () => {
        if (focusableElements == null) {
          focusableElements = getTabbableContent(floatingFocusElement);
        }
        return focusableElements[0] || floatingFocusElement;
      };
      let elToFocus;
      if (resolvedInitialFocus === true || resolvedInitialFocus === null) {
        elToFocus = getDefaultFocusElement();
      } else {
        elToFocus = resolveRef(resolvedInitialFocus);
      }
      elToFocus = elToFocus || getDefaultFocusElement();
      const hadFocusInside = contains(floatingFocusElement, activeElement(doc));
      const openEvent = storeContext.openEvent;
      const openedByVirtualPress = (openEvent == null ? void 0 : openEvent.type) === "mousedown" && isVirtualClick(openEvent);
      void enqueueFocus(elToFocus, {
        sync: openedByVirtualPress,
        preventScroll: elToFocus === floatingFocusElement,
        shouldFocus() {
          if (!openRef.current) {
            return false;
          }
          if (hadFocusInside) {
            return true;
          }
          const currentActiveElement = activeElement(doc);
          const focusMovedInside = currentActiveElement !== elToFocus && contains(floatingFocusElement, currentActiveElement);
          return !focusMovedInside;
        }
      });
    });
  }, [disabled4, open5, floatingFocusElement, getTabbableContent, initialFocusRef, openInteractionTypeRef, openRef, storeContext]);
  const pendingReturnFocusRef = React20.useRef(null);
  useIsoLayoutEffect(() => {
    if (disabled4 || !floatingFocusElement) {
      pendingReturnFocusRef.current = null;
      return void 0;
    }
    if (pendingReturnFocusRef.current) {
      pendingReturnFocusRef.current.cancelled = true;
      pendingReturnFocusRef.current = null;
    }
    const doc = ownerDocument(floatingFocusElement);
    const elementFocusedBeforeOpen = activeElement(doc);
    const preferPreviousFocus = openInteractionTypeRef.current == null;
    addPreviouslyFocusedElement(elementFocusedBeforeOpen === doc.body && !preferPreviousFocus ? domReference : elementFocusedBeforeOpen);
    function onOpenChangeLocal(details) {
      var _a2;
      if (!details.open) {
        closeTypeRef.current = getEventType(details.nativeEvent, lastInteractionTypeRef.current);
      }
      if (details.reason === reason_parts_exports.focusOut && ((_a2 = details.triggerElement) == null ? void 0 : _a2.hasAttribute(createAttribute("focus-guard"))) || details.reason === reason_parts_exports.triggerHover && details.nativeEvent.type === "mouseleave") {
        preventReturnFocusRef.current = true;
      }
      if (details.reason !== reason_parts_exports.outsidePress) {
        return;
      }
      let canReturnFocus = store.select("popupParentNodeId") != null || isVirtualClick(details.nativeEvent) || isVirtualPointerEvent(details.nativeEvent);
      if (!canReturnFocus) {
        ownerDocument(floatingFocusElement).createElement("div").focus({
          get preventScroll() {
            canReturnFocus = true;
            return false;
          }
        });
      }
      preventReturnFocusRef.current = !canReturnFocus;
    }
    events.on("openChange", onOpenChangeLocal);
    function getDefaultReturnElement() {
      const referenceReturnElement = (domReference == null ? void 0 : domReference.isConnected) ? domReference : null;
      const previousReturnElement = (elementFocusedBeforeOpen == null ? void 0 : elementFocusedBeforeOpen.isConnected) && getNodeName(elementFocusedBeforeOpen) !== "body" ? elementFocusedBeforeOpen : null;
      return (preferPreviousFocus ? previousReturnElement || referenceReturnElement : referenceReturnElement || previousReturnElement) || getPreviouslyFocusedElement() || null;
    }
    return () => {
      events.off("openChange", onOpenChangeLocal);
      const activeEl = activeElement(doc);
      const insideElements = getResolvedInsideElements();
      const isFocusInsideFloatingTree = contains(floating, activeEl) || insideElements.some((element) => contains(element, activeEl)) || (tree == null ? void 0 : tree.descendantContains(
        store.select("popupNodeId"),
        activeEl,
        /* includeClosed */
        true
      ));
      const returnFocusValueOrFn = returnFocusRef.current;
      const closeType = closeTypeRef.current;
      const returnFocusValue = typeof returnFocusValueOrFn === "function" ? returnFocusValueOrFn(closeType) : returnFocusValueOrFn;
      const explicitReturnElement = typeof returnFocusValue === "object" && resolveRef(returnFocusValue);
      const defaultReturnElement = getDefaultReturnElement();
      const defaultReturnPortal = closest(defaultReturnElement, `[${createAttribute("portal")}]`);
      const floatingPortal = closest(floating, `[${createAttribute("portal")}]`);
      const isFocusInsidePortal = contains(floatingPortal, activeEl);
      const job = {
        cancelled: false
      };
      pendingReturnFocusRef.current = job;
      queueMicrotask(() => {
        if (pendingReturnFocusRef.current === job) {
          pendingReturnFocusRef.current = null;
        }
        const returnElement = returnFocusValue === void 0 || returnFocusValue === false ? null : explicitReturnElement || ((defaultReturnPortal == null ? void 0 : defaultReturnPortal.isConnected) === false ? getDefaultReturnElement() : defaultReturnElement);
        let tabbableReturnElement = getFirstTabbableElement(returnElement);
        if ((tabbableReturnElement == null ? void 0 : tabbableReturnElement.isConnected) && closest(tabbableReturnElement, "[hidden]")) {
          tabbableReturnElement = [activeEl, doc.body].includes(activeElement(doc)) ? getPreviouslyFocusedElement(true) || null : null;
        }
        const hasExplicitReturnFocus = (
          // eslint-disable-next-line react-hooks/exhaustive-deps
          explicitReturnFocusRef.current ?? typeof returnFocusValueOrFn !== "boolean"
        );
        if (!job.cancelled && returnFocusValueOrFn && !preventReturnFocusRef.current && isHTMLElement(tabbableReturnElement) && // If the focus moved somewhere else after mount, avoid returning focus
        // since it likely entered a different element which should be
        // respected: https://github.com/floating-ui/floating-ui/issues/2607
        (hasExplicitReturnFocus || tabbableReturnElement === activeEl || activeEl === doc.body || // The focused element was removed with the popup's portal.
        isFocusInsidePortal && !(floatingPortal == null ? void 0 : floatingPortal.isConnected) || isFocusInsideFloatingTree)) {
          const focusOptions = {
            preventScroll: true
          };
          if (closeType === "keyboard") {
            focusOptions.focusVisible = true;
          }
          tabbableReturnElement.focus(focusOptions);
        }
        preventReturnFocusRef.current = false;
      });
    };
  }, [disabled4, floating, floatingFocusElement, returnFocusRef, explicitReturnFocusRef, openInteractionTypeRef, events, tree, domReference, getResolvedInsideElements, store]);
  useIsoLayoutEffect(() => {
    if (!parts_exports.engine.webkit || open5 || !floating) {
      return;
    }
    const activeEl = activeElement(ownerDocument(floating));
    if (!isHTMLElement(activeEl) || !isTypeableElement(activeEl)) {
      return;
    }
    if (contains(floating, activeEl)) {
      activeEl.blur();
    }
  }, [open5, floating]);
  useIsoLayoutEffect(() => {
    if (disabled4 || !portalContext) {
      return void 0;
    }
    portalContext.setFocusManagerState({
      modal,
      closeOnFocusOut,
      open: open5,
      onOpenChange: store.setOpen,
      domReference
    });
    return () => {
      portalContext.setFocusManagerState(null);
    };
  }, [disabled4, portalContext, modal, open5, store, closeOnFocusOut, domReference]);
  useIsoLayoutEffect(() => {
    if (disabled4 || !floatingFocusElement) {
      return void 0;
    }
    handleTabIndex(floatingFocusElement);
    return () => {
      queueMicrotask(clearDisconnectedPreviouslyFocusedElements);
    };
  }, [disabled4, floatingFocusElement]);
  const shouldRenderGuards = !disabled4 && (modal ? !isUntrappedTypeableCombobox : portalContext != null);
  return (0, import_jsx_runtime3.jsxs)(React20.Fragment, {
    children: [shouldRenderGuards && (0, import_jsx_runtime3.jsx)(FocusGuard, {
      "data-type": "inside",
      ref: mergedBeforeGuardRef,
      onFocus: (event) => {
        var _a2, _b;
        if (modal) {
          const els = getTabbableContent();
          (_a2 = els[els.length - 1]) == null ? void 0 : _a2.focus();
        } else if (portalContext == null ? void 0 : portalContext.portalNode) {
          preventReturnFocusRef.current = false;
          if (isOutsideEvent(event, portalContext.portalNode)) {
            const nextTabbable = getNextTabbable(domReference);
            nextTabbable == null ? void 0 : nextTabbable.focus();
          } else {
            (_b = resolveRef(previousFocusableElement) ?? portalContext.beforeOutsideRef.current) == null ? void 0 : _b.focus();
          }
        }
      }
    }), children, shouldRenderGuards && (0, import_jsx_runtime3.jsx)(FocusGuard, {
      "data-type": "inside",
      ref: mergedAfterGuardRef,
      onFocus: (event) => {
        var _a2, _b;
        if (modal) {
          (_a2 = getTabbableContent()[0]) == null ? void 0 : _a2.focus();
        } else if (portalContext == null ? void 0 : portalContext.portalNode) {
          if (closeOnFocusOut) {
            preventReturnFocusRef.current = true;
          }
          if (isOutsideEvent(event, portalContext.portalNode)) {
            const prevTabbable = getPreviousTabbable(domReference);
            prevTabbable == null ? void 0 : prevTabbable.focus();
          } else {
            (_b = resolveRef(nextFocusableElement) ?? portalContext.afterOutsideRef.current ?? getTabbableNearElement(domReference, 1, floating)) == null ? void 0 : _b.focus();
          }
        }
      }
    })]
  });
}

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/dialog/portal/DialogPortalContext.mjs
var React21 = __toESM(require_react(), 1);
var DialogPortalContext = React21.createContext(void 0);
if (true) DialogPortalContext.displayName = "DialogPortalContext";
function useDialogPortalContext() {
  const value = React21.useContext(DialogPortalContext);
  if (value === void 0) {
    throw new Error(true ? formatErrorMessage_default(26, "<Dialog.Portal> is missing.") : formatErrorMessage_default(26));
  }
  return value;
}

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/internals/useOpenChangeComplete.mjs
var React22 = __toESM(require_react(), 1);

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/internals/useAnimationsFinished.mjs
var ReactDOM3 = __toESM(require_react_dom(), 1);

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/utils/getFiniteAnimations.mjs
function isFiniteAnimation(animation) {
  var _a2;
  const timing = (_a2 = animation.effect) == null ? void 0 : _a2.getTiming();
  return (timing == null ? void 0 : timing.duration) !== Infinity && (timing == null ? void 0 : timing.iterations) !== Infinity;
}

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/internals/useAnimationsFinished.mjs
function createMicrotaskQueue(flush) {
  let pending = [];
  return (item) => {
    if (!pending.length) {
      queueMicrotask(() => {
        const items = pending;
        pending = [];
        flush(items);
      });
    }
    pending.push(item);
  };
}
var getAnimationsBatched = createMicrotaskQueue((lookups) => {
  const animationsByElement = /* @__PURE__ */ new Map();
  for (const [element] of lookups) {
    animationsByElement.set(element, void 0);
  }
  let remaining = animationsByElement.size;
  let animatedRoot;
  let animationsByTarget;
  for (const [element, callback] of lookups) {
    let animations = animationsByElement.get(element);
    if (!animations) {
      remaining -= 1;
      const root = element.getRootNode();
      if (root === animatedRoot && !animationsByTarget) {
        animationsByTarget = /* @__PURE__ */ new Map();
        for (const animation of root.getAnimations()) {
          const effect = animation.effect;
          if (!effect.pseudoElement) {
            animationsByTarget.set(effect.target, [...animationsByTarget.get(effect.target) ?? [], animation]);
          }
        }
      }
      animations = root === animatedRoot ? animationsByTarget.get(element) ?? [] : element.getAnimations();
      if (remaining > 1 && animations.length && element.isConnected && root.getAnimations) {
        animatedRoot ?? (animatedRoot = root);
      }
      animationsByElement.set(element, animations);
    }
    callback(animations);
  }
});
var flushBeforePaint = createFlushBeforePaint();
function useAnimationsFinished(elementOrRef, waitForStartingStyleRemoved, batch) {
  const frame = useAnimationFrame();
  return useStableCallback((fnToExecute, signal) => {
    frame.cancel();
    const element = resolveRef(elementOrRef);
    if (element == null) {
      return;
    }
    const resolvedElement = element;
    const done = () => {
      if (!batch) {
        ReactDOM3.flushSync(fnToExecute);
        return;
      }
      flushBeforePaint(() => {
        if (!(signal == null ? void 0 : signal.aborted)) {
          fnToExecute();
        }
      });
    };
    if (typeof resolvedElement.getAnimations !== "function" || globalThis.BASE_UI_ANIMATIONS_DISABLED) {
      fnToExecute();
      return;
    }
    function exec() {
      getAnimationsBatched([resolvedElement, waitForAnimations]);
    }
    function waitForAnimations(animations) {
      Promise.all(animations.filter(isFiniteAnimation).map((animation) => animation.finished.then(NOOP))).then(() => {
        if (!(signal == null ? void 0 : signal.aborted)) {
          done();
        }
      }, () => {
        if (!(signal == null ? void 0 : signal.aborted)) {
          exec();
        }
      });
    }
    if (waitForStartingStyleRemoved) {
      const startingStyleAttribute = startingStyle;
      if (!resolvedElement.hasAttribute(startingStyleAttribute)) {
        frame.request(exec);
        return;
      }
      const attributeObserver = new MutationObserver(() => {
        if (!resolvedElement.hasAttribute(startingStyleAttribute)) {
          attributeObserver.disconnect();
          exec();
        }
      });
      attributeObserver.observe(resolvedElement, {
        attributes: true,
        attributeFilter: [startingStyleAttribute]
      });
      signal == null ? void 0 : signal.addEventListener("abort", () => attributeObserver.disconnect(), {
        once: true
      });
      return;
    }
    frame.request(exec);
  });
}

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/internals/useOpenChangeComplete.mjs
function useOpenChangeComplete(parameters) {
  const {
    enabled = true,
    open: open5,
    ref,
    batch,
    restartKey,
    onComplete: onCompleteParam
  } = parameters;
  const onComplete = useStableCallback(onCompleteParam);
  const runOnceAnimationsFinish = useAnimationsFinished(ref, open5, batch);
  React22.useEffect(() => {
    if (!enabled) {
      return void 0;
    }
    const abortController = new AbortController();
    runOnceAnimationsFinish(onComplete, abortController.signal);
    return () => {
      abortController.abort();
    };
  }, [enabled, open5, onComplete, runOnceAnimationsFinish, restartKey]);
}

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/dialog/popup/useDialogPopupKeyDown.mjs
var React24 = __toESM(require_react(), 1);

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/internals/composite/composite.mjs
var ARROW_UP2 = "ArrowUp";
var ARROW_DOWN2 = "ArrowDown";
var ARROW_LEFT2 = "ArrowLeft";
var ARROW_RIGHT2 = "ArrowRight";
var HOME = "Home";
var END = "End";
var COMPOSITE_KEYS = /* @__PURE__ */ new Set([ARROW_UP2, ARROW_DOWN2, ARROW_LEFT2, ARROW_RIGHT2, HOME, END]);

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/internals/composite/constants.mjs
var COMPOSITE_ROOT_ATTRIBUTE = "data-base-ui-composite-root";

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/menu/positioner/MenuPositionerContext.mjs
var React23 = __toESM(require_react(), 1);
var MenuPositionerContext = React23.createContext(void 0);
if (true) MenuPositionerContext.displayName = "MenuPositionerContext";

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/dialog/popup/useDialogPopupKeyDown.mjs
function useDialogPopupKeyDown() {
  const insideMenu = React24.useContext(MenuPositionerContext) != null;
  return function onKeyDown(event) {
    if (COMPOSITE_KEYS.has(event.key) && (insideMenu || closest(event.currentTarget, `[${COMPOSITE_ROOT_ATTRIBUTE}]`))) {
      event.stopPropagation();
    }
  };
}

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/utils/popups/popupStoreUtils.mjs
var React25 = __toESM(require_react(), 1);
var FOCUSABLE_POPUP_PROPS = {
  tabIndex: -1,
  [FOCUSABLE_ATTRIBUTE]: ""
};
function createDefaultInitialFocus(popupRef) {
  return (interactionType) => interactionType === "touch" ? popupRef.current : true;
}
function syncTriggerCount(store) {
  if (store.select("open")) {
    store.set("triggerCount", store.context.triggerElements.size);
  }
}
function useTriggerRegistration(id, store) {
  const registrationRef = React25.useRef(null);
  return useStableCallback((element) => {
    const registration = registrationRef.current;
    if (registration !== null) {
      if (registration.element === element && registration.store === store && registration.id === id) {
        return;
      }
      registrationRef.current = null;
      const registeredStore = registration.store;
      if (registeredStore.context.triggerElements.getById(registration.id) === registration.element) {
        registeredStore.context.triggerElements.delete(registration.id);
        syncTriggerCount(registeredStore);
      }
    }
    if (element !== null && id !== void 0) {
      registrationRef.current = {
        store,
        id,
        element
      };
      store.context.triggerElements.add(id, element);
      syncTriggerCount(store);
    }
  });
}
function useTriggerDataForwarding(triggerId, triggerElementRef, store, stateUpdates) {
  const isMountedByThisTrigger = store.useState("isMountedByTrigger", triggerId);
  const baseRegisterTrigger = useTriggerRegistration(triggerId, store);
  const applyTriggerData = useStableCallback((element) => {
    const open5 = store.select("open");
    const activeTriggerId = store.select("activeTriggerId");
    if (activeTriggerId === triggerId) {
      const changes = {
        activeTriggerElement: element,
        ...open5 ? stateUpdates : null
      };
      store.update(changes);
      return;
    }
    if (activeTriggerId == null && open5 && !store.state.openedWithoutTrigger) {
      const changes = {
        activeTriggerId: triggerId ?? null,
        activeTriggerElement: element,
        ...stateUpdates
      };
      store.update(changes);
    }
  });
  const registerTrigger = useStableCallback((element) => {
    baseRegisterTrigger(element);
    if (element) {
      applyTriggerData(element);
    }
  });
  useIsoLayoutEffect(() => {
    registerTrigger(triggerElementRef.current);
    return () => registerTrigger(null);
  }, [registerTrigger, triggerElementRef, store, triggerId]);
  useIsoLayoutEffect(() => {
    if (isMountedByThisTrigger) {
      const changes = {
        activeTriggerElement: triggerElementRef.current,
        ...stateUpdates
      };
      store.update(changes);
    }
  }, [isMountedByThisTrigger, store, triggerElementRef, ...Object.values(stateUpdates)]);
  return {
    registerTrigger,
    isMountedByThisTrigger
  };
}
function usePopupInteractionProps(store, statePart) {
  store.useSyncedValues(statePart);
  useIsoLayoutEffect(() => () => {
    store.update({
      activeTriggerProps: EMPTY_OBJECT,
      inactiveTriggerProps: EMPTY_OBJECT,
      popupProps: EMPTY_OBJECT
    });
  }, [store]);
}

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/dialog/popup/DialogPopupCssVars.mjs
var DialogPopupCssVars_exports = {};
__export(DialogPopupCssVars_exports, {
  nestedDialogs: () => nestedDialogs
});
var nestedDialogs = "--nested-dialogs";

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/dialog/popup/DialogPopupDataAttributes.mjs
var DialogPopupDataAttributes_exports = {};
__export(DialogPopupDataAttributes_exports, {
  closed: () => closed2,
  endingStyle: () => endingStyle3,
  nested: () => nested,
  nestedDialogOpen: () => nestedDialogOpen,
  open: () => open2,
  startingStyle: () => startingStyle3
});
var open2 = CommonPopupDataAttributes_exports.open;
var closed2 = CommonPopupDataAttributes_exports.closed;
var startingStyle3 = CommonPopupDataAttributes_exports.startingStyle;
var endingStyle3 = CommonPopupDataAttributes_exports.endingStyle;
var nested = "data-nested";
var nestedDialogOpen = "data-nested-dialog-open";

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/dialog/utils/stateAttributesMapping.mjs
var dialogStateAttributesMapping = {
  ...popupTransitionStateMapping,
  nestedDialogOpen(value) {
    return value ? {
      [nestedDialogOpen]: ""
    } : null;
  }
};

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/dialog/popup/DialogPopup.mjs
var import_jsx_runtime4 = __toESM(require_jsx_runtime(), 1);
var DialogPopup = React26.forwardRef(function DialogPopup2(componentProps, forwardedRef) {
  const {
    render,
    className,
    style,
    finalFocus,
    initialFocus,
    id: idProp,
    ...elementProps
  } = componentProps;
  const store = useDialogRootContext();
  const onKeyDown = useDialogPopupKeyDown();
  const descriptionElementId = store.useState("descriptionElementId");
  const disablePointerDismissal = store.useState("disablePointerDismissal");
  const rootPopupProps = store.useState("popupProps");
  const modal = store.useState("modal");
  const mounted = store.useState("mounted");
  const nested3 = store.useState("nested");
  const nestedOpenDialogCount = store.useState("nestedOpenDialogCount");
  const open5 = store.useState("open");
  const openMethod = store.useState("openMethod");
  const titleElementId = store.useState("titleElementId");
  const transitionStatus = store.useState("transitionStatus");
  const role = store.useState("role");
  const defaultPopupId = store.useState("defaultPopupId");
  useDialogPortalContext();
  useOpenChangeComplete({
    open: open5,
    ref: store.context.popupRef,
    onComplete() {
      var _a2, _b;
      if (open5) {
        (_b = (_a2 = store.context).onOpenChangeComplete) == null ? void 0 : _b.call(_a2, true);
      }
    }
  });
  const resolvedInitialFocus = initialFocus === void 0 ? createDefaultInitialFocus(store.context.popupRef) : initialFocus;
  const nestedDialogOpen3 = nestedOpenDialogCount > 0;
  const setPopupElement = store.useStateSetter("popupElement");
  const state = {
    open: open5,
    nested: nested3,
    transitionStatus,
    nestedDialogOpen: nestedDialogOpen3
  };
  const element = useRenderElement("div", componentProps, {
    state,
    props: [rootPopupProps, {
      id: idProp ?? defaultPopupId,
      "aria-labelledby": titleElementId,
      "aria-describedby": descriptionElementId,
      role,
      ...FOCUSABLE_POPUP_PROPS,
      hidden: !mounted,
      onKeyDown,
      style: {
        [nestedDialogs]: nestedOpenDialogCount
      }
    }, elementProps],
    ref: [forwardedRef, store.context.popupRef, setPopupElement],
    stateAttributesMapping: dialogStateAttributesMapping
  });
  return (0, import_jsx_runtime4.jsx)(FloatingFocusManager, {
    store,
    openInteractionType: openMethod,
    disabled: !mounted,
    closeOnFocusOut: !disablePointerDismissal,
    initialFocus: resolvedInitialFocus,
    returnFocus: finalFocus,
    modal: modal !== false,
    restoreFocus: "popup",
    children: element
  });
});
if (true) DialogPopup.displayName = "DialogPopup";

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/dialog/portal/DialogPortal.mjs
var React28 = __toESM(require_react(), 1);

// node_modules/.pnpm/@base-ui+utils@0.6.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/utils/inertValue.mjs
function inertValue(value) {
  if (isReactVersionAtLeast(19)) {
    return value;
  }
  return value ? "true" : void 0;
}

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/utils/popups/InternalBackdrop.mjs
var React27 = __toESM(require_react(), 1);
var import_jsx_runtime5 = __toESM(require_jsx_runtime(), 1);
var InternalBackdrop = React27.forwardRef(function InternalBackdrop2(props, ref) {
  const {
    cutout,
    ...otherProps
  } = props;
  let clipPath;
  if (cutout) {
    const rect = cutout.getBoundingClientRect();
    clipPath = `polygon(0% 0%,100% 0%,100% 100%,0% 100%,0% 0%,${rect.left}px ${rect.top}px,${rect.left}px ${rect.bottom}px,${rect.right}px ${rect.bottom}px,${rect.right}px ${rect.top}px,${rect.left}px ${rect.top}px)`;
  }
  return (0, import_jsx_runtime5.jsx)("div", {
    ref,
    role: "presentation",
    "data-base-ui-inert": "",
    ...otherProps,
    style: {
      position: "fixed",
      inset: 0,
      userSelect: "none",
      WebkitUserSelect: "none",
      clipPath
    }
  });
});
if (true) InternalBackdrop.displayName = "InternalBackdrop";

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/dialog/portal/DialogPortal.mjs
var import_jsx_runtime6 = __toESM(require_jsx_runtime(), 1);
var DialogPortal = React28.forwardRef(function DialogPortal2(props, forwardedRef) {
  const {
    keepMounted = false,
    ...portalProps
  } = props;
  const store = useDialogRootContext();
  const mounted = store.useState("mounted");
  const modal = store.useState("modal");
  const open5 = store.useState("open");
  if (!mounted && !keepMounted) {
    return null;
  }
  return (0, import_jsx_runtime6.jsx)(DialogPortalContext.Provider, {
    value: keepMounted,
    children: (0, import_jsx_runtime6.jsxs)(FloatingPortal, {
      ref: forwardedRef,
      ...portalProps,
      children: [mounted && modal === true && (0, import_jsx_runtime6.jsx)(InternalBackdrop, {
        ref: store.context.internalBackdropRef,
        inert: inertValue(!open5)
      }), props.children]
    })
  });
});
if (true) DialogPortal.displayName = "DialogPortal";

// node_modules/.pnpm/@base-ui+utils@0.6.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/utils/fastHooks.mjs
var React29 = __toESM(require_react(), 1);
var hooks = [];
var currentInstance = void 0;
function getInstance() {
  return currentInstance;
}
function register(hook) {
  hooks.push(hook);
}
function fastComponent(fn) {
  const FastComponent = (props, forwardedRef) => {
    const instance = useRefWithInit(createInstance).current;
    let result;
    try {
      currentInstance = instance;
      for (const hook of hooks) {
        hook.before(instance);
      }
      result = fn(props, forwardedRef);
      for (const hook of hooks) {
        hook.after(instance);
      }
      instance.didInitialize = true;
    } finally {
      currentInstance = void 0;
    }
    return result;
  };
  FastComponent.displayName = fn.displayName || fn.name;
  return FastComponent;
}
function fastComponentRef(fn) {
  return React29.forwardRef(fastComponent(fn));
}
function createInstance() {
  return {
    didInitialize: false
  };
}

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/dialog/root/useRenderDialogRoot.mjs
var React41 = __toESM(require_react(), 1);

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/dialog/root/useDialogRoot.mjs
var React31 = __toESM(require_react(), 1);

// node_modules/.pnpm/@base-ui+utils@0.6.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/utils/useScrollLock.mjs
var originalHtmlStyles = {};
var originalBodyStyles = {};
var originalHtmlScrollBehavior = "";
function getViewportScroller(html, body) {
  return isOverflowElement(html) ? html : body;
}
function isPageScrollLocked(win, html, body) {
  return /hidden|clip/.test(win.getComputedStyle(getViewportScroller(html, body)).overflowY);
}
function hasInsetScrollbars(referenceElement) {
  if (typeof document === "undefined") {
    return false;
  }
  const doc = ownerDocument(referenceElement);
  const win = getWindow(doc);
  return win.innerWidth - doc.documentElement.clientWidth > 0;
}
function supportsStableScrollbarGutter(html, body) {
  const supported = typeof CSS !== "undefined" && CSS.supports && CSS.supports("scrollbar-gutter", "stable");
  if (!supported) {
    return false;
  }
  const scrollContainer = getViewportScroller(html, body);
  const originalScrollContainerOverflowY = scrollContainer.style.overflowY;
  const originalHtmlStyleGutter = html.style.scrollbarGutter;
  html.style.scrollbarGutter = "stable";
  scrollContainer.style.overflowY = "scroll";
  const before = scrollContainer.offsetWidth;
  scrollContainer.style.overflowY = "hidden";
  const after = scrollContainer.offsetWidth;
  scrollContainer.style.overflowY = originalScrollContainerOverflowY;
  html.style.scrollbarGutter = originalHtmlStyleGutter;
  return before === after;
}
function preventScrollOverlayScrollbars(html, body) {
  const elementToLock = getViewportScroller(html, body);
  const originalElementToLockStyles = {
    overflowY: elementToLock.style.overflowY,
    overflowX: elementToLock.style.overflowX
  };
  Object.assign(elementToLock.style, {
    overflowY: "hidden",
    overflowX: "hidden"
  });
  return () => {
    Object.assign(elementToLock.style, originalElementToLockStyles);
  };
}
function preventScrollInsetScrollbars(win, html, body) {
  var _a2;
  let scrollTop = 0;
  let scrollLeft = 0;
  let updateGutterOnly = false;
  const resizeFrame = AnimationFrame.create();
  if (parts_exports.engine.webkit && (((_a2 = win.visualViewport) == null ? void 0 : _a2.scale) ?? 1) !== 1) {
    return () => {
    };
  }
  function lockScroll() {
    const htmlStyles = win.getComputedStyle(html);
    const bodyStyles = win.getComputedStyle(body);
    const htmlScrollbarGutterValue = htmlStyles.scrollbarGutter || "";
    const hasBothEdges = htmlScrollbarGutterValue.includes("both-edges");
    const scrollbarGutterValue = hasBothEdges ? "stable both-edges" : "stable";
    scrollTop = html.scrollTop;
    scrollLeft = html.scrollLeft;
    originalHtmlStyles = {
      scrollbarGutter: html.style.scrollbarGutter,
      overflowY: html.style.overflowY,
      overflowX: html.style.overflowX
    };
    originalHtmlScrollBehavior = html.style.scrollBehavior;
    originalBodyStyles = {
      position: body.style.position,
      height: body.style.height,
      width: body.style.width,
      boxSizing: body.style.boxSizing,
      overflowY: body.style.overflowY,
      overflowX: body.style.overflowX,
      scrollBehavior: body.style.scrollBehavior
    };
    const isScrollableY = html.scrollHeight > html.clientHeight;
    const isScrollableX = html.scrollWidth > html.clientWidth;
    const hasConstantOverflowY = htmlStyles.overflowY === "scroll" || bodyStyles.overflowY === "scroll";
    const hasConstantOverflowX = htmlStyles.overflowX === "scroll" || bodyStyles.overflowX === "scroll";
    const scrollbarWidth = Math.max(0, win.innerWidth - body.clientWidth);
    const scrollbarHeight = Math.max(0, win.innerHeight - body.clientHeight);
    const marginY = parseFloat(bodyStyles.marginTop) + parseFloat(bodyStyles.marginBottom);
    const marginX = parseFloat(bodyStyles.marginLeft) + parseFloat(bodyStyles.marginRight);
    const elementToLock = getViewportScroller(html, body);
    updateGutterOnly = supportsStableScrollbarGutter(html, body);
    if (updateGutterOnly) {
      html.style.scrollbarGutter = scrollbarGutterValue;
      elementToLock.style.overflowY = "hidden";
      elementToLock.style.overflowX = "hidden";
      return;
    }
    Object.assign(html.style, {
      scrollbarGutter: scrollbarGutterValue,
      overflowY: "hidden",
      overflowX: "hidden"
    });
    if (isScrollableY || hasConstantOverflowY) {
      html.style.overflowY = "scroll";
    }
    if (isScrollableX || hasConstantOverflowX) {
      html.style.overflowX = "scroll";
    }
    Object.assign(body.style, {
      position: "relative",
      height: marginY || scrollbarHeight ? `calc(100dvh - ${marginY + scrollbarHeight}px)` : "100dvh",
      width: marginX || scrollbarWidth ? `calc(100vw - ${marginX + scrollbarWidth}px)` : "100vw",
      boxSizing: "border-box",
      // Assign the longhands that `cleanup` restores, so nothing is left behind.
      overflowY: "hidden",
      overflowX: "hidden",
      scrollBehavior: "unset"
    });
    body.scrollTop = scrollTop;
    body.scrollLeft = scrollLeft;
    html.setAttribute("data-base-ui-scroll-locked", "");
    html.style.scrollBehavior = "unset";
  }
  function cleanup() {
    Object.assign(html.style, originalHtmlStyles);
    Object.assign(body.style, originalBodyStyles);
    if (!updateGutterOnly) {
      html.scrollTop = scrollTop;
      html.scrollLeft = scrollLeft;
      html.removeAttribute("data-base-ui-scroll-locked");
      html.style.scrollBehavior = originalHtmlScrollBehavior;
    }
  }
  function handleResize() {
    cleanup();
    resizeFrame.request(lockScroll);
  }
  lockScroll();
  const unsubscribeResize = addEventListener(win, "resize", handleResize);
  return () => {
    resizeFrame.cancel();
    cleanup();
    if (typeof win.removeEventListener === "function") {
      unsubscribeResize();
    }
  };
}
var ScrollLocker = class {
  constructor() {
    __publicField(this, "lockCount", 0);
    __publicField(this, "restore", null);
    __publicField(this, "timeoutLock", Timeout.create());
    __publicField(this, "timeoutUnlock", Timeout.create());
    __publicField(this, "release", () => {
      this.lockCount -= 1;
      if (this.lockCount === 0 && this.restore) {
        this.timeoutUnlock.start(0, this.unlock);
      }
    });
    __publicField(this, "unlock", () => {
      if (this.lockCount === 0 && this.restore) {
        this.restore();
        this.restore = null;
      }
    });
  }
  acquire(referenceElement) {
    this.lockCount += 1;
    if (this.lockCount === 1 && this.restore === null) {
      this.timeoutLock.start(0, () => this.lock(referenceElement));
    }
    return this.release;
  }
  lock(referenceElement) {
    if (this.lockCount === 0 || this.restore !== null) {
      return;
    }
    const doc = ownerDocument(referenceElement);
    const html = doc.documentElement;
    const body = doc.body;
    const win = getWindow(html);
    if (isPageScrollLocked(win, html, body)) {
      const observer = new win.MutationObserver(() => {
        if (isPageScrollLocked(win, html, body)) {
          return;
        }
        observer.disconnect();
        this.restore = null;
        this.lock(referenceElement);
      });
      const options = {
        attributes: true
      };
      observer.observe(html, options);
      observer.observe(body, options);
      this.restore = () => observer.disconnect();
      return;
    }
    const hasOverlayScrollbars = parts_exports.os.ios || !hasInsetScrollbars(referenceElement);
    this.restore = hasOverlayScrollbars ? preventScrollOverlayScrollbars(html, body) : preventScrollInsetScrollbars(win, html, body);
  }
};
var SCROLL_LOCKER = new ScrollLocker();
function useScrollLock(enabled = true, referenceElement = null) {
  useIsoLayoutEffect(() => {
    if (!enabled) {
      return void 0;
    }
    return SCROLL_LOCKER.acquire(referenceElement);
  }, [enabled, referenceElement]);
}

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/utils/popups/interactions/useDismiss.mjs
var React30 = __toESM(require_react(), 1);
var openCount = 0;
var escapeLayers = /* @__PURE__ */ new WeakMap();
var pressLayers = /* @__PURE__ */ new WeakMap();
var alwaysTrue = () => true;
function useDismiss(store, props = {}) {
  const {
    enabled = true,
    escapeKey: escapeKey2 = true,
    outsidePress: outsidePressProp = alwaysTrue,
    outsidePressEvent = "sloppy",
    referencePress,
    bubbles
  } = props;
  const open5 = store.useState("open");
  const positionerElement = store.useState("positionerElement");
  const storeContext = store.context;
  const {
    events
  } = storeContext;
  const tree = store.useState("popupTree");
  const outsidePress2 = useStableCallback(outsidePressProp);
  const getOutsidePressEventProp = useStableCallback(() => outsidePressEvent);
  const escapeKeyBubbles = typeof bubbles === "boolean" ? bubbles : (bubbles == null ? void 0 : bubbles.escapeKey) ?? false;
  const outsidePressBubbles = bubbles !== false;
  const pressStartedInsideRef = React30.useRef(false);
  const pressStartPreventedRef = React30.useRef(false);
  const suppressNextOutsideClickRef = React30.useRef(false);
  const sawPressWhileOpenRef = React30.useRef(false);
  const compositionEndPendingRef = React30.useRef(false);
  const currentPointerTypeRef = React30.useRef("");
  const touchStateRef = React30.useRef(null);
  const cancelDismissOnEndTimeout = useTimeout();
  const clearInsideReactTreeTimeout = useTimeout();
  const compositionTimeout = useTimeout();
  const clearInsideReactTree = useStableCallback(() => {
    clearInsideReactTreeTimeout.clear();
    storeContext.insideReactTree = false;
  });
  const isEventWithinOwnElements = useStableCallback((event) => {
    return isEventTargetWithin(event, store.select("positionerElement")) || isEventTargetWithin(event, store.select("anchorElement"));
  });
  const closeOnReferencePress = useStableCallback((event) => {
    if (!(referencePress == null ? void 0 : referencePress())) {
      return;
    }
    store.setOpen(false, createChangeEventDetails(reason_parts_exports.triggerPress, event.nativeEvent));
  });
  const closeOnEscapeKeyDown = useStableCallback((event) => {
    if (!open5 || !enabled || !escapeKey2 || event.key !== "Escape") {
      return;
    }
    const native = isReactEvent(event) ? event.nativeEvent : event;
    const isImeKey = native.keyCode === 229;
    if (compositionEndPendingRef.current || native.isComposing || isImeKey) {
      return;
    }
    if (!escapeKeyBubbles && (tree == null ? void 0 : tree.hasBlockingChild(store.select("popupNodeId"), "escapeKeyBubbles"))) {
      return;
    }
    const eventDetails = createChangeEventDetails(reason_parts_exports.escapeKey, native);
    store.setOpen(false, eventDetails);
    if (!eventDetails.isCanceled) {
      event.preventDefault();
    }
    if (!escapeKeyBubbles && !eventDetails.isPropagationAllowed) {
      event.stopPropagation();
    }
  });
  const layer = React30.useMemo(() => {
    if (!open5) {
      return 0;
    }
    openCount += 1;
    return openCount;
  }, [open5]);
  const markInsideReactTree = useStableCallback(() => {
    storeContext.insideReactTree = true;
    clearInsideReactTreeTimeout.start(0, clearInsideReactTree);
  });
  const markPressStartedInsideReactTree = useStableCallback((event) => {
    if (!open5 || !enabled || event.button !== 0) {
      return;
    }
    const target = getTarget(event.nativeEvent);
    if (!contains(store.select("positionerElement"), target)) {
      return;
    }
    if (!pressStartedInsideRef.current) {
      pressStartedInsideRef.current = true;
      pressStartPreventedRef.current = false;
    }
  });
  const markInsidePressStartPrevented = useStableCallback((event) => {
    if (!open5 || !enabled) {
      return;
    }
    if (!(event.defaultPrevented || event.nativeEvent.defaultPrevented)) {
      return;
    }
    if (pressStartedInsideRef.current) {
      pressStartPreventedRef.current = true;
    }
  });
  React30.useEffect(() => {
    function handleOpenChange(details) {
      if (!details.open) {
        sawPressWhileOpenRef.current = false;
      }
    }
    events.on("openChange", handleOpenChange);
    return () => {
      events.off("openChange", handleOpenChange);
    };
  }, [events]);
  React30.useEffect(() => clearInsideReactTree, [clearInsideReactTree]);
  React30.useEffect(() => {
    if (!open5 || !enabled) {
      if (!open5) {
        sawPressWhileOpenRef.current = false;
        compositionEndPendingRef.current = false;
        currentPointerTypeRef.current = "";
        touchStateRef.current = null;
      }
      return clearInsideReactTree;
    }
    storeContext.escapeKeyBubbles = escapeKeyBubbles;
    storeContext.outsidePressBubbles = outsidePressBubbles;
    const preventedPressSuppressionTimeout = new Timeout();
    const doc = ownerDocument(positionerElement);
    function handleCompositionEnd() {
      compositionEndPendingRef.current = true;
      compositionTimeout.start(
        // 0ms or 1ms don't work in Safari. 5ms appears to consistently work.
        // Only apply to WebKit for the test to remain 0ms.
        parts_exports.engine.webkit ? 5 : 0,
        () => {
          compositionEndPendingRef.current = false;
        }
      );
    }
    function suppressImmediateOutsideClickAfterPreventedStart() {
      suppressNextOutsideClickRef.current = true;
      preventedPressSuppressionTimeout.start(0, () => {
        suppressNextOutsideClickRef.current = false;
      });
    }
    function resetPressStartState() {
      pressStartedInsideRef.current = false;
      pressStartPreventedRef.current = false;
    }
    function getOutsidePressEvent() {
      const type = currentPointerTypeRef.current;
      const computedType = type === "pen" || !type ? "mouse" : type;
      const outsidePressEventValue = getOutsidePressEventProp();
      const resolved = typeof outsidePressEventValue === "function" ? outsidePressEventValue() : outsidePressEventValue;
      if (typeof resolved === "string") {
        return resolved;
      }
      return resolved[computedType];
    }
    function shouldIgnoreEvent(event) {
      const computedOutsidePressEvent = getOutsidePressEvent();
      return computedOutsidePressEvent === "intentional" && event.type !== "click" || computedOutsidePressEvent === "sloppy" && event.type === "click";
    }
    function isEventWithinFloatingTree(event) {
      return isEventWithinOwnElements(event) || (tree == null ? void 0 : tree.descendants(store.select("popupNodeId")).some((node) => {
        var _a2;
        return isEventTargetWithin(event, (_a2 = node.context) == null ? void 0 : _a2.elements.floating);
      }));
    }
    function closeOnPressOutside(event) {
      if (shouldIgnoreEvent(event)) {
        if (event.type !== "click" && !isEventWithinOwnElements(event)) {
          preventedPressSuppressionTimeout.clear();
          suppressNextOutsideClickRef.current = false;
        }
        clearInsideReactTree();
        return;
      }
      if (storeContext.insideReactTree) {
        clearInsideReactTree();
        return;
      }
      if ((pressLayers.get(event) ?? 0) > layer) {
        return;
      }
      const target = getTarget(event);
      const inertSelector = `[${createAttribute("inert")}]`;
      const targetRoot = isElement(target) ? target.getRootNode() : null;
      const markers = Array.from((isShadowRoot(targetRoot) ? targetRoot : ownerDocument(store.select("positionerElement"))).querySelectorAll(inertSelector));
      const triggers = store.context.triggerElements;
      if (triggers.hasMatchingElement((trigger) => contains(trigger, target))) {
        return;
      }
      let targetRootAncestor = isElement(target) ? target : null;
      while (targetRootAncestor && !isLastTraversableNode(targetRootAncestor)) {
        const nextParent = getParentNode(targetRootAncestor);
        if (isLastTraversableNode(nextParent) || !isElement(nextParent)) {
          break;
        }
        targetRootAncestor = nextParent;
      }
      if (markers.length && isElement(target) && !isRootElement(target) && // Clicked on a direct ancestor (e.g. FloatingOverlay).
      !contains(target, store.select("positionerElement")) && // If the target root element contains none of the markers, then the
      // element was injected after the floating element rendered.
      markers.every((marker) => !contains(targetRootAncestor, marker))) {
        return;
      }
      if (isHTMLElement(target) && !("touches" in event)) {
        const lastTraversableNode = isLastTraversableNode(target);
        const style = getComputedStyle(target);
        const scrollRe = /auto|scroll/;
        const isScrollableX = lastTraversableNode || scrollRe.test(style.overflowX);
        const isScrollableY = lastTraversableNode || scrollRe.test(style.overflowY);
        const canScrollX = isScrollableX && target.clientWidth > 0 && target.scrollWidth > target.clientWidth;
        const canScrollY = isScrollableY && target.clientHeight > 0 && target.scrollHeight > target.clientHeight;
        const isRTL = style.direction === "rtl";
        const pressedVerticalScrollbar = canScrollY && (isRTL ? event.offsetX <= target.offsetWidth - target.clientWidth : event.offsetX > target.clientWidth);
        const pressedHorizontalScrollbar = canScrollX && event.offsetY > target.clientHeight;
        if (pressedVerticalScrollbar || pressedHorizontalScrollbar) {
          return;
        }
      }
      if (isEventWithinFloatingTree(event)) {
        return;
      }
      if (getOutsidePressEvent() === "intentional") {
        if (event.detail !== 0 && !isVirtualClick(event) && !sawPressWhileOpenRef.current) {
          return;
        }
        if (suppressNextOutsideClickRef.current) {
          preventedPressSuppressionTimeout.clear();
          suppressNextOutsideClickRef.current = false;
          return;
        }
      }
      if (!outsidePress2(event)) {
        return;
      }
      if (tree == null ? void 0 : tree.hasBlockingChild(store.select("popupNodeId"), "outsidePressBubbles")) {
        return;
      }
      store.setOpen(false, createChangeEventDetails(reason_parts_exports.outsidePress, event));
      clearInsideReactTree();
    }
    function handlePointerDown(event) {
      if (getOutsidePressEvent() !== "sloppy" || event.pointerType === "touch" || !store.select("open") || isEventWithinOwnElements(event)) {
        return;
      }
      closeOnPressOutside(event);
    }
    function handleTouchStart(event) {
      if (getOutsidePressEvent() !== "sloppy" || !store.select("open") || isEventWithinOwnElements(event)) {
        return;
      }
      const touch = event.touches[0];
      if (touch) {
        touchStateRef.current = {
          startTime: Date.now(),
          startX: touch.clientX,
          startY: touch.clientY,
          dismissOnTouchEnd: false,
          dismissOnMouseDown: true
        };
        cancelDismissOnEndTimeout.start(1e3, () => {
          if (touchStateRef.current) {
            touchStateRef.current.dismissOnTouchEnd = false;
            touchStateRef.current.dismissOnMouseDown = false;
          }
        });
      }
    }
    function addTargetEventListenerOnce(event, listener) {
      const target = getTarget(event);
      if (!target) {
        return;
      }
      const unsubscribe2 = addEventListener(target, event.type, (currentEvent) => {
        unsubscribe2();
        if (currentEvent === event) {
          listener(event);
        }
      });
    }
    function handleTouchStartCapture(event) {
      currentPointerTypeRef.current = "touch";
      addTargetEventListenerOnce(event, handleTouchStart);
    }
    function closeOnPressOutsideCapture(event) {
      cancelDismissOnEndTimeout.clear();
      if (event.type === "pointerdown") {
        if (event.button === 0) {
          sawPressWhileOpenRef.current = true;
        }
        currentPointerTypeRef.current = event.pointerType;
      }
      if (event.type === "mousedown" && touchStateRef.current && !touchStateRef.current.dismissOnMouseDown) {
        return;
      }
      addTargetEventListenerOnce(event, (targetEvent) => {
        if (targetEvent.type === "pointerdown") {
          handlePointerDown(targetEvent);
        } else {
          closeOnPressOutside(targetEvent);
        }
      });
    }
    function handlePressEndCapture(event) {
      if (event.type === "pointercancel") {
        sawPressWhileOpenRef.current = false;
      }
      if (!pressStartedInsideRef.current) {
        return;
      }
      const pressStartedInsideDefaultPrevented = pressStartPreventedRef.current;
      resetPressStartState();
      if (getOutsidePressEvent() !== "intentional") {
        return;
      }
      if (event.type === "pointercancel") {
        if (pressStartedInsideDefaultPrevented) {
          suppressImmediateOutsideClickAfterPreventedStart();
        }
        return;
      }
      if (isEventWithinFloatingTree(event)) {
        return;
      }
      if (pressStartedInsideDefaultPrevented) {
        suppressImmediateOutsideClickAfterPreventedStart();
        return;
      }
      if (!outsidePress2(event)) {
        return;
      }
      preventedPressSuppressionTimeout.clear();
      suppressNextOutsideClickRef.current = true;
      clearInsideReactTree();
    }
    function handleTouchMove(event) {
      if (getOutsidePressEvent() !== "sloppy" || !touchStateRef.current || isEventWithinOwnElements(event)) {
        return;
      }
      const touch = event.touches[0];
      if (!touch) {
        return;
      }
      const deltaX = Math.abs(touch.clientX - touchStateRef.current.startX);
      const deltaY = Math.abs(touch.clientY - touchStateRef.current.startY);
      const distance = Math.sqrt(deltaX * deltaX + deltaY * deltaY);
      if (distance > 5) {
        touchStateRef.current.dismissOnTouchEnd = true;
      }
      if (distance > 10) {
        closeOnPressOutside(event);
        cancelDismissOnEndTimeout.clear();
        touchStateRef.current = null;
      }
    }
    function handleTouchMoveCapture(event) {
      addTargetEventListenerOnce(event, handleTouchMove);
    }
    function handleTouchEnd(event) {
      if (getOutsidePressEvent() !== "sloppy" || !touchStateRef.current || isEventWithinOwnElements(event)) {
        return;
      }
      if (touchStateRef.current.dismissOnTouchEnd) {
        closeOnPressOutside(event);
      }
      cancelDismissOnEndTimeout.clear();
      touchStateRef.current = null;
    }
    function handleTouchEndCapture(event) {
      addTargetEventListenerOnce(event, handleTouchEnd);
    }
    function recordPressLayer(event) {
      if (isEventTargetWithin(event, store.select("positionerElement"))) {
        pressLayers.set(event, Math.max(pressLayers.get(event) ?? 0, layer));
      }
    }
    const unsubscribe = mergeCleanups(addEventListener(doc, "pointerdown", recordPressLayer, true), addEventListener(doc, "mousedown", recordPressLayer, true), addEventListener(doc, "click", recordPressLayer, true), addEventListener(doc, "touchmove", recordPressLayer, {
      capture: true,
      passive: true
    }), addEventListener(doc, "touchend", recordPressLayer, {
      capture: true,
      passive: true
    }), escapeKey2 && mergeCleanups(addEventListener(doc, "keydown", (event) => {
      if (!escapeKeyBubbles) {
        escapeLayers.set(event, Math.max(escapeLayers.get(event) ?? 0, layer));
      }
    }, true), addEventListener(doc, "keydown", (event) => {
      if (layer >= (escapeLayers.get(event) ?? 0)) {
        closeOnEscapeKeyDown(event);
      }
    }), addEventListener(doc, "compositionend", handleCompositionEnd)), addEventListener(doc, "click", closeOnPressOutsideCapture, true), addEventListener(doc, "pointerdown", closeOnPressOutsideCapture, true), addEventListener(doc, "pointerup", handlePressEndCapture, true), addEventListener(doc, "pointercancel", handlePressEndCapture, true), addEventListener(doc, "mousedown", closeOnPressOutsideCapture, true), addEventListener(doc, "mouseup", handlePressEndCapture, true), addEventListener(doc, "touchstart", handleTouchStartCapture, {
      capture: true,
      passive: true
    }), addEventListener(doc, "touchmove", handleTouchMoveCapture, {
      capture: true,
      passive: true
    }), addEventListener(doc, "touchend", handleTouchEndCapture, {
      capture: true,
      passive: true
    }));
    return () => {
      unsubscribe();
      preventedPressSuppressionTimeout.clear();
      resetPressStartState();
      suppressNextOutsideClickRef.current = false;
    };
  }, [storeContext, positionerElement, escapeKey2, outsidePress2, open5, enabled, escapeKeyBubbles, outsidePressBubbles, closeOnEscapeKeyDown, layer, clearInsideReactTree, getOutsidePressEventProp, isEventWithinOwnElements, tree, store, cancelDismissOnEndTimeout, compositionTimeout]);
  const reference = React30.useMemo(() => ({
    onKeyDown: closeOnEscapeKeyDown,
    onPointerDown: closeOnReferencePress,
    onClick: closeOnReferencePress
  }), [closeOnEscapeKeyDown, closeOnReferencePress]);
  const floating = React30.useMemo(() => ({
    onKeyDown: closeOnEscapeKeyDown,
    // `onMouseDown` may be blocked if `event.preventDefault()` is called in
    // `onPointerDown`, such as with <NumberField.ScrubArea>.
    // See https://github.com/mui/base-ui/pull/3379
    onPointerDown: markInsidePressStartPrevented,
    onMouseDown: markInsidePressStartPrevented,
    onClickCapture: markInsideReactTree,
    onMouseDownCapture(event) {
      markInsideReactTree();
      markPressStartedInsideReactTree(event);
    },
    onPointerDownCapture(event) {
      markInsideReactTree();
      markPressStartedInsideReactTree(event);
    },
    onMouseUpCapture: markInsideReactTree,
    onTouchEndCapture: markInsideReactTree,
    onTouchMoveCapture: markInsideReactTree
  }), [closeOnEscapeKeyDown, markInsideReactTree, markPressStartedInsideReactTree, markInsidePressStartPrevented]);
  return React30.useMemo(() => enabled ? {
    reference,
    floating,
    trigger: reference
  } : {}, [enabled, reference, floating]);
}

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/dialog/root/useDialogRoot.mjs
function DialogInteractions({
  store,
  parentContext,
  isDrawer
}) {
  const open5 = store.useState("open");
  const mounted = store.useState("mounted");
  const disablePointerDismissal = store.useState("disablePointerDismissal");
  const modal = store.useState("modal");
  const popupElement = store.useState("popupElement");
  const [ownNestedOpenDialogs, setOwnNestedOpenDialogs] = React31.useState(0);
  const [ownNestedOpenDrawers, setOwnNestedOpenDrawers] = React31.useState(0);
  const isTopmost = ownNestedOpenDialogs === 0;
  const dismiss = useDismiss(store, {
    outsidePressEvent() {
      if (store.context.internalBackdropRef.current || store.context.backdropRef.current) {
        return "intentional";
      }
      return {
        mouse: modal === "trap-focus" ? "sloppy" : "intentional",
        touch: "sloppy"
      };
    },
    outsidePress(event) {
      if (!store.context.outsidePressEnabledRef.current) {
        return false;
      }
      if ("button" in event && event.button !== 0) {
        return false;
      }
      if ("touches" in event) {
        if (event.type === "touchend") {
          if (event.changedTouches.length !== 1 || event.touches.length !== 0) {
            return false;
          }
        } else if (event.touches.length !== 1) {
          return false;
        }
      }
      const target = getTarget(event);
      if (isTopmost && !disablePointerDismissal) {
        if (modal) {
          const internalBackdrop = store.context.internalBackdropRef.current;
          const backdrop = store.context.backdropRef.current;
          return internalBackdrop || backdrop ? internalBackdrop === target || backdrop === target || // `target` can be the document, which contains the popup but isn't an element.
          contains(target, popupElement) && !(isElement(target) && target.hasAttribute("data-base-ui-portal")) : true;
        }
        return true;
      }
      return false;
    },
    escapeKey: isTopmost
  });
  useScrollLock(open5 && modal === true, popupElement);
  store.useContextCallback("onNestedDialogOpen", (dialogCount, drawerCount) => {
    if (!store.select("open") && !store.select("mounted")) {
      return;
    }
    setOwnNestedOpenDialogs(dialogCount);
    setOwnNestedOpenDrawers(drawerCount);
  });
  useIsoLayoutEffect(() => {
    if (!open5 && !mounted) {
      setOwnNestedOpenDialogs(0);
      setOwnNestedOpenDrawers(0);
    }
  }, [open5, mounted]);
  useIsoLayoutEffect(() => {
    var _a2;
    if (!open5) {
      return void 0;
    }
    (_a2 = parentContext == null ? void 0 : parentContext.onNestedDialogOpen) == null ? void 0 : _a2.call(parentContext, ownNestedOpenDialogs + 1, ownNestedOpenDrawers + (isDrawer ? 1 : 0));
    return () => {
      var _a3;
      return (_a3 = parentContext == null ? void 0 : parentContext.onNestedDialogOpen) == null ? void 0 : _a3.call(parentContext, 0, 0);
    };
  }, [isDrawer, open5, ownNestedOpenDialogs, ownNestedOpenDrawers, parentContext]);
  usePopupInteractionProps(store, {
    // `enabled` is not passed to `useDismiss`, so its props are always defined,
    // and `trigger` is the same object as `reference`.
    activeTriggerProps: dismiss.reference,
    inactiveTriggerProps: dismiss.trigger,
    // DialogPopup and DrawerPopup spread `FOCUSABLE_POPUP_PROPS` directly, so
    // this only needs to carry the dismiss handlers.
    popupProps: dismiss.floating,
    nestedOpenDialogCount: ownNestedOpenDialogs,
    nestedOpenDrawerCount: ownNestedOpenDrawers
  });
  return null;
}

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/dialog/store/DialogStore.mjs
var React36 = __toESM(require_react(), 1);

// node_modules/.pnpm/reselect@5.4.0/node_modules/reselect/dist/reselect.mjs
var runCacheSizeCheck = (cacheSize, funcName) => {
  let stack = void 0;
  try {
    throw new Error();
  } catch (e) {
    ({ stack } = e);
  }
  console.warn(`A function memoized with weakMapMemoize${funcName ? ` (\`${funcName}\`)` : ""} has seen over ${cacheSize} distinct values for the same primitive argument position.
Results keyed by primitive arguments are held strongly and are only released by \`clearCache()\`, so this cache will keep growing for as long as the function keeps seeing new values.
If it is called with ever-changing primitives (ids, offsets, timestamps), pass the \`maxSize\` option to bound the cache, switch to \`lruMemoize\`, or call \`.clearCache()\` at a suitable point.
See https://reselect.js.org/api/development-only-checks#cachesizecheck for details.`, { stack });
};
var globalDevModeChecks = {
  inputStabilityCheck: "once",
  identityFunctionCheck: "once",
  cacheSizeCheck: "once"
};
var UNTERMINATED = 0;
var TERMINATED = 1;
function createCacheNode() {
  return {
    s: UNTERMINATED,
    v: void 0,
    o: null,
    p: null
  };
}
function getChild(node, arg) {
  if (typeof arg === "function" || typeof arg === "object" && arg !== null) {
    const objectCache = node.o;
    return objectCache === null ? void 0 : objectCache.get(arg);
  }
  const primitiveCache = node.p;
  return primitiveCache === null ? void 0 : primitiveCache.get(arg);
}
function weakMapMemoize(func, options = {}) {
  let fnNode = createCacheNode();
  const { resultEqualityCheck, maxSize } = options;
  const useGenerations = maxSize !== void 0;
  if (useGenerations && (!Number.isInteger(maxSize) || maxSize < 1)) throw new TypeError(`maxSize must be a positive integer, received: ${maxSize}`);
  let prevNode = null;
  let insertionCount = 0;
  let currentFirstNode;
  let previousFirstNode;
  let lastResult;
  let resultsCount = 0;
  let hasWarnedAboutCacheSize = false;
  function maybeFlipGenerations() {
    if (insertionCount >= maxSize) {
      prevNode = fnNode;
      fnNode = createCacheNode();
      insertionCount = 0;
    }
  }
  function memoized() {
    let cacheNode = fnNode;
    const { length } = arguments;
    for (let i = 0, l = length; i < l; i++) {
      const arg = arguments[i];
      if (typeof arg === "function" || typeof arg === "object" && arg !== null) {
        let objectCache = cacheNode.o;
        if (objectCache === null) cacheNode.o = objectCache = /* @__PURE__ */ new WeakMap();
        const objectNode = objectCache.get(arg);
        if (objectNode === void 0) {
          cacheNode = createCacheNode();
          objectCache.set(arg, cacheNode);
        } else cacheNode = objectNode;
      } else {
        let primitiveCache = cacheNode.p;
        if (primitiveCache === null) cacheNode.p = primitiveCache = /* @__PURE__ */ new Map();
        const primitiveNode = primitiveCache.get(arg);
        if (primitiveNode === void 0) {
          cacheNode = createCacheNode();
          primitiveCache.set(arg, cacheNode);
          if (true) {
            if (!useGenerations && primitiveCache.size > 1e3) {
              const { cacheSizeCheck } = globalDevModeChecks;
              if (cacheSizeCheck === "always" || cacheSizeCheck === "once" && !hasWarnedAboutCacheSize) {
                hasWarnedAboutCacheSize = true;
                runCacheSizeCheck(primitiveCache.size, func.name);
              }
            }
          }
        } else cacheNode = primitiveNode;
      }
    }
    if (cacheNode.s === TERMINATED) return cacheNode.v;
    insertionCount++;
    if (prevNode !== null) {
      let prevCacheNode = prevNode;
      for (let i = 0, l = length; i < l; i++) {
        const arg = arguments[i];
        let next;
        if (typeof arg === "function" || typeof arg === "object" && arg !== null) {
          const prevObjectCache = prevCacheNode.o;
          next = prevObjectCache !== null ? prevObjectCache.get(arg) : void 0;
        } else {
          const prevPrimitiveCache = prevCacheNode.p;
          next = prevPrimitiveCache !== null ? prevPrimitiveCache.get(arg) : void 0;
        }
        if (next === void 0) {
          prevCacheNode = null;
          break;
        }
        prevCacheNode = next;
      }
      if (prevCacheNode !== null && prevCacheNode.s === TERMINATED) {
        const promotedNode = cacheNode;
        promotedNode.s = TERMINATED;
        promotedNode.v = prevCacheNode.v;
        maybeFlipGenerations();
        return prevCacheNode.v;
      }
    }
    const terminatedNode = cacheNode;
    let result = func.apply(null, arguments);
    resultsCount++;
    if (resultEqualityCheck) {
      const firstNode = getChild(fnNode, arguments[0]);
      if (firstNode !== currentFirstNode) {
        previousFirstNode = currentFirstNode;
        currentFirstNode = firstNode;
      }
      let lastNode = previousFirstNode;
      for (let i = 1; i < length && lastNode !== void 0; i++) lastNode = getChild(lastNode, arguments[i]);
      const sameKeyResult = lastNode && lastNode.v;
      const computed = result;
      if (sameKeyResult != null && resultEqualityCheck(sameKeyResult, result)) result = sameKeyResult;
      else if (lastResult != null && lastResult !== sameKeyResult && resultEqualityCheck(lastResult, result)) result = lastResult;
      if (result !== computed) resultsCount--;
      lastResult = result;
    }
    terminatedNode.s = TERMINATED;
    terminatedNode.v = result;
    if (useGenerations) maybeFlipGenerations();
    return result;
  }
  memoized.clearCache = () => {
    fnNode = createCacheNode();
    prevNode = null;
    insertionCount = 0;
    currentFirstNode = previousFirstNode = lastResult = void 0;
    memoized.resetResultsCount();
    if (true) hasWarnedAboutCacheSize = false;
  };
  memoized.resultsCount = () => resultsCount;
  memoized.resetResultsCount = () => {
    resultsCount = 0;
  };
  return memoized;
}
var runIdentityFunctionCheck = (resultFunc, inputSelectorsResults, outputSelectorResult) => {
  if (inputSelectorsResults.length === 1 && inputSelectorsResults[0] === outputSelectorResult) {
    let isInputSameAsOutput = false;
    try {
      const emptyObject = {};
      if (resultFunc(emptyObject) === emptyObject) isInputSameAsOutput = true;
    } catch {
    }
    if (isInputSameAsOutput) {
      let stack = void 0;
      try {
        throw new Error();
      } catch (e) {
        ({ stack } = e);
      }
      console.warn("The result function returned its own inputs without modification. e.g\n`createSelector([state => state.todos], todos => todos)`\nThis could lead to inefficient memoization and unnecessary re-renders.\nEnsure transformation logic is in the result function, and extraction logic is in the input selectors.", { stack });
    }
  }
};
var withoutResultEqualityCheck = (option) => {
  if (option === null || typeof option !== "object" || !("resultEqualityCheck" in option)) return option;
  const optionCopy = { ...option };
  delete optionCopy.resultEqualityCheck;
  return optionCopy;
};
var runInputStabilityCheck = (inputSelectorResultsObject, options, inputSelectorArgs) => {
  const { memoize, memoizeOptions } = options;
  const { inputSelectorResults, inputSelectorResultsCopy } = inputSelectorResultsObject;
  const probeMemoizeOptions = [];
  const { length } = memoizeOptions;
  for (let i = 0; i < length; i++) probeMemoizeOptions.push(withoutResultEqualityCheck(memoizeOptions[i]));
  const createAnEmptyObject = memoize(() => ({}), ...probeMemoizeOptions);
  if (!(createAnEmptyObject.apply(null, inputSelectorResults) === createAnEmptyObject.apply(null, inputSelectorResultsCopy))) {
    let stack = void 0;
    try {
      throw new Error();
    } catch (e) {
      ({ stack } = e);
    }
    console.warn("An input selector returned a different result when passed same arguments.\nThis means your output selector will likely run more frequently than intended.\nAvoid returning a new reference inside your input selector, e.g.\n`createSelector([state => state.todos.map(todo => todo.id)], todoIds => todoIds.length)`", {
      arguments: inputSelectorArgs,
      firstInputs: inputSelectorResults,
      secondInputs: inputSelectorResultsCopy,
      stack
    });
  }
};
function assertIsFunction(func, errorMessage = `expected a function, instead received ${typeof func}`) {
  if (typeof func !== "function") throw new TypeError(errorMessage);
}
function assertIsObject(object, errorMessage = `expected an object, instead received ${typeof object}`) {
  if (typeof object !== "object") throw new TypeError(errorMessage);
}
function assertIsArrayOfFunctions(array, errorMessage = `expected all items to be functions, instead received the following types: `) {
  if (!array.every((item) => typeof item === "function")) {
    const itemTypes = array.map((item) => typeof item === "function" ? `function ${item.name || "unnamed"}()` : typeof item).join(", ");
    throw new TypeError(`${errorMessage}[${itemTypes}]`);
  }
}
var ensureIsArray = (item) => {
  return Array.isArray(item) ? item : [item];
};
function getDependencies(createSelectorArgs) {
  const dependencies = Array.isArray(createSelectorArgs[0]) ? createSelectorArgs[0] : createSelectorArgs;
  assertIsArrayOfFunctions(dependencies, `createSelector expects all input-selectors to be functions, but received the following types: `);
  return dependencies;
}
function collectInputSelectorResults(dependencies, inputSelectorArgs) {
  const { length } = dependencies;
  const inputSelectorResults = new Array(length);
  for (let i = 0; i < length; i++) inputSelectorResults[i] = dependencies[i].apply(null, inputSelectorArgs);
  return inputSelectorResults;
}
function createSelectorCreator(memoizeOrOptions, ...memoizeOptionsFromArgs) {
  const createSelectorCreatorOptions = typeof memoizeOrOptions === "function" ? {
    memoize: memoizeOrOptions,
    memoizeOptions: memoizeOptionsFromArgs
  } : memoizeOrOptions;
  const createSelector2 = (...createSelectorArgs) => {
    let recomputations = 0;
    let dependencyRecomputations = 0;
    let lastResult;
    let directlyPassedOptions = {};
    let resultFunc = createSelectorArgs.pop();
    if (resultFunc === void 0 && createSelectorArgs.length === 2 && Array.isArray(createSelectorArgs[0])) resultFunc = createSelectorArgs.pop();
    else if (typeof resultFunc === "object") {
      directlyPassedOptions = resultFunc;
      resultFunc = createSelectorArgs.pop();
    }
    assertIsFunction(resultFunc, `createSelector expects an output function after the inputs, but received: [${typeof resultFunc}]`);
    const combinedOptions = {
      ...createSelectorCreatorOptions,
      ...directlyPassedOptions
    };
    const { memoize, memoizeOptions = [], argsMemoize = weakMapMemoize, argsMemoizeOptions = [] } = combinedOptions;
    const finalMemoizeOptions = ensureIsArray(memoizeOptions);
    const finalArgsMemoizeOptions = ensureIsArray(argsMemoizeOptions);
    const dependencies = getDependencies(createSelectorArgs);
    const memoizedResultFunc = memoize(function recomputationWrapper() {
      recomputations++;
      return resultFunc.apply(null, arguments);
    }, ...finalMemoizeOptions);
    let firstRun = true;
    const { devModeChecks } = combinedOptions;
    const selector = argsMemoize(function dependenciesChecker() {
      dependencyRecomputations++;
      const { length } = dependencies;
      const inputSelectorResults = new Array(length);
      for (let i = 0; i < length; i++) inputSelectorResults[i] = dependencies[i].apply(null, arguments);
      lastResult = memoizedResultFunc.apply(null, inputSelectorResults);
      if ((firstRun || devModeChecks !== void 0 || globalDevModeChecks.identityFunctionCheck === "always" || globalDevModeChecks.inputStabilityCheck === "always") && true) {
        const identityFunctionCheck = devModeChecks !== void 0 && Object.prototype.hasOwnProperty.call(devModeChecks, "identityFunctionCheck") ? devModeChecks.identityFunctionCheck : globalDevModeChecks.identityFunctionCheck;
        const inputStabilityCheck = devModeChecks !== void 0 && Object.prototype.hasOwnProperty.call(devModeChecks, "inputStabilityCheck") ? devModeChecks.inputStabilityCheck : globalDevModeChecks.inputStabilityCheck;
        if (identityFunctionCheck === "always" || identityFunctionCheck === "once" && firstRun) runIdentityFunctionCheck(resultFunc, inputSelectorResults, lastResult);
        if (inputStabilityCheck === "always" || inputStabilityCheck === "once" && firstRun) {
          const inputSelectorResultsCopy = collectInputSelectorResults(dependencies, arguments);
          runInputStabilityCheck({
            inputSelectorResults,
            inputSelectorResultsCopy
          }, {
            memoize,
            memoizeOptions: finalMemoizeOptions
          }, arguments);
        }
      }
      firstRun = false;
      return lastResult;
    }, ...finalArgsMemoizeOptions);
    return Object.assign(selector, {
      resultFunc,
      memoizedResultFunc,
      dependencies,
      dependencyRecomputations: () => dependencyRecomputations,
      resetDependencyRecomputations: () => {
        dependencyRecomputations = 0;
      },
      lastResult: () => lastResult,
      recomputations: () => recomputations,
      resetRecomputations: () => {
        recomputations = 0;
      },
      memoize,
      argsMemoize
    });
  };
  Object.assign(createSelector2, { withTypes: () => createSelector2 });
  return createSelector2;
}
var createSelector = createSelectorCreator(weakMapMemoize);
var createStructuredSelector = Object.assign((inputSelectorsObject, selectorCreator = createSelector) => {
  assertIsObject(inputSelectorsObject, `createStructuredSelector expects first argument to be an object where each property is a selector, instead received a ${typeof inputSelectorsObject}`);
  const inputSelectorKeys = Object.keys(inputSelectorsObject);
  return selectorCreator(inputSelectorKeys.map((key) => inputSelectorsObject[key]), (...inputSelectorResults) => {
    const composition = {};
    for (let i = 0; i < inputSelectorResults.length; i++) composition[inputSelectorKeys[i]] = inputSelectorResults[i];
    return composition;
  });
}, { withTypes: () => createStructuredSelector });
var referenceEqualityCheck = (a, b) => a === b;
function lruMemoize(func, equalityCheckOrOptions) {
  const { equalityCheck = referenceEqualityCheck, maxSize = 1, resultEqualityCheck } = typeof equalityCheckOrOptions === "object" ? equalityCheckOrOptions : { equalityCheck: equalityCheckOrOptions };
  let resultsCount = 0;
  let entries = [];
  function memoized() {
    const { length } = arguments;
    const current = entries;
    const size = current.length;
    const newest = current[0];
    if (newest !== void 0 && newest.key.length === length) {
      const { key } = newest;
      let i2 = 0;
      while (i2 < length && equalityCheck(key[i2], arguments[i2])) i2++;
      if (i2 === length) return newest.value;
    }
    for (let j = 1; j < size; j++) {
      const entry = current[j];
      const { key } = entry;
      if (key.length === length) {
        let i2 = 0;
        while (i2 < length && equalityCheck(key[i2], arguments[i2])) i2++;
        if (i2 === length) {
          for (; j > 0; j--) current[j] = current[j - 1];
          current[0] = entry;
          return entry.value;
        }
      }
    }
    const args = new Array(length);
    for (let i2 = 0; i2 < length; i2++) args[i2] = arguments[i2];
    let value = func.apply(null, arguments);
    resultsCount++;
    if (resultEqualityCheck) {
      const latest = entries;
      const latestSize = latest.length;
      for (let j = 0; j < latestSize; j++) if (resultEqualityCheck(latest[j].value, value)) {
        value = latest[j].value;
        resultsCount !== 0 && resultsCount--;
        break;
      }
    }
    const target = entries;
    let i = target.length;
    if (i && !(i + 1 <= maxSize)) i--;
    for (; i > 0; i--) target[i] = target[i - 1];
    target[0] = {
      key: args,
      value
    };
    return value;
  }
  memoized.clearCache = () => {
    entries = [];
    memoized.resetResultsCount();
  };
  memoized.resultsCount = () => resultsCount;
  memoized.resetResultsCount = () => {
    resultsCount = 0;
  };
  return memoized;
}

// node_modules/.pnpm/@base-ui+utils@0.6.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/utils/store/createSelectorMemoized.mjs
var MEMOIZE_OPTIONS = {
  maxSize: 1,
  equalityCheck: Object.is
};
var reselectCreateSelector = createSelectorCreator({
  memoize: lruMemoize,
  memoizeOptions: MEMOIZE_OPTIONS
});
var createSelectorMemoizedWithOptions = (options) => {
  const memoizeOptions = options == null ? void 0 : options.memoizeOptions;
  let resolvedOptions = options;
  if (options !== void 0) {
    if (options.memoize !== void 0) {
      if (memoizeOptions === void 0) {
        resolvedOptions = {
          ...options,
          memoizeOptions: void 0
        };
      }
    } else if (typeof memoizeOptions === "object" && memoizeOptions !== null && !Array.isArray(memoizeOptions)) {
      resolvedOptions = {
        ...options,
        memoizeOptions: {
          ...MEMOIZE_OPTIONS,
          ...memoizeOptions
        }
      };
    }
  }
  return (...inputs) => {
    const cache = /* @__PURE__ */ new WeakMap();
    let nextCacheId = 1;
    const combiner = inputs[inputs.length - 1];
    const selectors2 = inputs.length === 1 ? [(x) => x, combiner] : inputs;
    const nSelectors = selectors2.length - 1;
    const argsLength = combiner.length === 0 ? 0 : combiner.length - nSelectors;
    if (argsLength < 0 || argsLength > 3) {
      throw new Error(true ? formatErrorMessage_default(2, "Unsupported number of arguments") : formatErrorMessage_default(2));
    }
    const selector = (state, a1, a2, a3) => {
      let cacheKey = state.__cacheKey__;
      if (!cacheKey) {
        cacheKey = {
          id: nextCacheId
        };
        state.__cacheKey__ = cacheKey;
        nextCacheId += 1;
      }
      let fn = cache.get(cacheKey);
      if (!fn) {
        let reselectArgs = selectors2;
        const selectorArgs = [void 0, void 0, void 0];
        switch (argsLength) {
          case 0:
            break;
          case 1: {
            reselectArgs = [...selectors2.slice(0, -1), () => selectorArgs[0], combiner];
            break;
          }
          case 2: {
            reselectArgs = [...selectors2.slice(0, -1), () => selectorArgs[0], () => selectorArgs[1], combiner];
            break;
          }
          default: {
            reselectArgs = [...selectors2.slice(0, -1), () => selectorArgs[0], () => selectorArgs[1], () => selectorArgs[2], combiner];
            break;
          }
        }
        if (resolvedOptions) {
          reselectArgs = [...reselectArgs, resolvedOptions];
        }
        fn = reselectCreateSelector(...reselectArgs);
        fn.selectorArgs = selectorArgs;
        cache.set(cacheKey, fn);
      }
      switch (argsLength) {
        case 3:
          fn.selectorArgs[2] = a3;
        case 2:
          fn.selectorArgs[1] = a2;
        case 1:
          fn.selectorArgs[0] = a1;
        case 0:
        default:
      }
      switch (argsLength) {
        case 0:
          return fn(state);
        case 1:
          return fn(state, a1);
        case 2:
          return fn(state, a1, a2);
        default:
          return fn(state, a1, a2, a3);
      }
    };
    return selector;
  };
};
var createSelectorMemoized = createSelectorMemoizedWithOptions();

// node_modules/.pnpm/@base-ui+utils@0.6.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/utils/store/useStore.mjs
var React32 = __toESM(require_react(), 1);
var import_shim = __toESM(require_shim(), 1);
var import_with_selector = __toESM(require_with_selector(), 1);
var canUseRawUseSyncExternalStore = isReactVersionAtLeast(19);
var useStoreImplementation = canUseRawUseSyncExternalStore ? useStoreFast : useStoreLegacy;
function useStore(store, selector, a1, a2, a3) {
  return useStoreImplementation(store, selector, a1, a2, a3);
}
function useStoreR19(store, selector, a1, a2, a3) {
  const getSelection = React32.useCallback(() => selector(store.getSnapshot(), a1, a2, a3), [store, selector, a1, a2, a3]);
  return (0, import_shim.useSyncExternalStore)(store.subscribe, getSelection, getSelection);
}
register({
  before(instance) {
    instance.syncIndex = 0;
    if (!instance.didInitialize) {
      instance.syncTick = 1;
      instance.syncHooks = [];
      instance.didChangeStore = true;
      instance.getSnapshot = () => {
        let didChange2 = false;
        for (let i = 0; i < instance.syncHooks.length; i += 1) {
          const hook = instance.syncHooks[i];
          const value = hook.selector(hook.store.state, hook.a1, hook.a2, hook.a3);
          if (!Object.is(hook.value, value)) {
            didChange2 = true;
            hook.value = value;
          }
        }
        if (didChange2) {
          instance.syncTick += 1;
        }
        return instance.syncTick;
      };
    }
  },
  after(instance) {
    if (instance.syncHooks.length > 0) {
      if (instance.didChangeStore) {
        instance.didChangeStore = false;
        instance.subscribe = (onStoreChange) => {
          const stores = /* @__PURE__ */ new Set();
          for (const hook of instance.syncHooks) {
            stores.add(hook.store);
          }
          const unsubscribes = [];
          for (const store of stores) {
            unsubscribes.push(store.subscribe(onStoreChange));
          }
          return () => {
            for (const unsubscribe of unsubscribes) {
              unsubscribe();
            }
          };
        };
      }
      (0, import_shim.useSyncExternalStore)(instance.subscribe, instance.getSnapshot, instance.getSnapshot);
    }
  }
});
function useStoreFast(store, selector, a1, a2, a3) {
  const instance = getInstance();
  if (!instance) {
    return useStoreR19(store, selector, a1, a2, a3);
  }
  const index = instance.syncIndex;
  instance.syncIndex += 1;
  let hook;
  if (!instance.didInitialize) {
    hook = {
      store,
      selector,
      a1,
      a2,
      a3,
      value: selector(store.getSnapshot(), a1, a2, a3)
    };
    instance.syncHooks.push(hook);
  } else {
    hook = instance.syncHooks[index];
    if (hook.store !== store || hook.selector !== selector || !Object.is(hook.a1, a1) || !Object.is(hook.a2, a2) || !Object.is(hook.a3, a3)) {
      if (hook.store !== store) {
        instance.didChangeStore = true;
      }
      hook.store = store;
      hook.selector = selector;
      hook.a1 = a1;
      hook.a2 = a2;
      hook.a3 = a3;
      hook.value = selector(store.getSnapshot(), a1, a2, a3);
    }
  }
  return hook.value;
}
function useStoreLegacy(store, selector, a1, a2, a3) {
  return (0, import_with_selector.useSyncExternalStoreWithSelector)(store.subscribe, store.getSnapshot, store.getSnapshot, (state) => selector(state, a1, a2, a3));
}

// node_modules/.pnpm/@base-ui+utils@0.6.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/utils/store/Store.mjs
var Store = class {
  /**
   * The current state of the store.
   * This property is updated immediately when the state changes as a result of calling {@link setState}, {@link update}, or {@link set}.
   * To subscribe to state changes, use the {@link useState} method. The value returned by {@link useState} is updated after the component renders (similarly to React's useState).
   * The values can be used directly (to avoid subscribing to the store) in effects or event handlers.
   *
   * Do not modify properties in state directly. Instead, use the provided methods to ensure proper state management and listener notification.
   */
  // Internal state to handle recursive `setState()` calls
  constructor(state) {
    /**
     * Registers a listener that will be called whenever the store's state changes.
     *
     * @param fn The listener function to be called on state changes.
     * @returns A function to unsubscribe the listener.
     */
    __publicField(this, "subscribe", (fn) => {
      this.listeners.add(fn);
      return () => {
        this.listeners.delete(fn);
      };
    });
    /**
     * Returns the current state of the store.
     */
    __publicField(this, "getSnapshot", () => {
      return this.state;
    });
    this.state = state;
    this.listeners = /* @__PURE__ */ new Set();
    this.updateTick = 0;
  }
  /**
   * Creates a store with the given initial state, constructing the class it is called on.
   * Calling it on a generic base class (e.g. `ReactStore.create(...)`) constructs that
   * class but degrades the inferred instance type to `Store`; use `new` there instead.
   */
  static create(state) {
    return new this(state);
  }
  /**
   * Updates the entire store's state and notifies all registered listeners.
   *
   * @param newState The new state to set for the store.
   */
  setState(newState) {
    if (this.state === newState) {
      return;
    }
    this.state = newState;
    this.updateTick += 1;
    const currentTick = this.updateTick;
    for (const listener of this.listeners) {
      if (currentTick !== this.updateTick) {
        return;
      }
      listener(newState);
    }
  }
  /**
   * Merges the provided changes into the current state and notifies listeners if there are changes.
   * Each value must match its state key. Pass an exact known subset rather than a broad
   * `Partial<State>`, which may contain `undefined` for required state fields.
   *
   * @param changes An object containing the changes to apply to the current state.
   */
  update(changes) {
    for (const key in changes) {
      if (!Object.is(this.state[key], changes[key])) {
        this.setState({
          ...this.state,
          ...changes
        });
        return;
      }
    }
  }
  /**
   * Sets a specific key in the store's state to a new value and notifies listeners if the value has changed.
   *
   * @param key The key in the store's state to update.
   * @param value The new value to set for the specified key.
   */
  set(key, value) {
    if (!Object.is(this.state[key], value)) {
      this.setState({
        ...this.state,
        [key]: value
      });
    }
  }
  /**
   * Gives the state a new reference and updates all registered listeners.
   */
  notifyAll() {
    const newState = {
      ...this.state
    };
    this.setState(newState);
  }
  use(selector, a1, a2, a3) {
    return useStore(this, selector, a1, a2, a3);
  }
};

// node_modules/.pnpm/@base-ui+utils@0.6.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/utils/store/ReactStore.mjs
var React33 = __toESM(require_react(), 1);
var ReactStore = class extends Store {
  /**
   * Creates a new ReactStore instance.
   *
   * @param state Initial state of the store.
   * @param context Non-reactive context values.
   * @param selectors Optional selectors for use with `useState`.
   */
  constructor(state, context = {}, selectors2) {
    super(state);
    this.context = context;
    this.selectors = selectors2;
  }
  /**
   * Non-reactive values such as refs, callbacks, etc.
   */
  /**
   * Synchronizes a single external value into the store.
   *
   * Note that the while the value in `state` is updated immediately, the value returned
   * by `useState` is updated before the next render (similarly to React's `useState`).
   */
  useSyncedValue(key, value) {
    React33.useDebugValue(key);
    const store = this;
    useIsoLayoutEffect(() => {
      if (store.state[key] !== value) {
        store.set(key, value);
      }
    }, [store, key, value]);
  }
  /**
   * Synchronizes a single external value into the store and
   * cleans it up (sets to `undefined`) on unmount.
   *
   * Note that the while the value in `state` is updated immediately, the value returned
   * by `useState` is updated before the next render (similarly to React's `useState`).
   */
  useSyncedValueWithCleanup(key, value) {
    const store = this;
    useIsoLayoutEffect(() => {
      if (store.state[key] !== value) {
        store.set(key, value);
      }
      return () => {
        store.set(key, void 0);
      };
    }, [store, key, value]);
  }
  /**
   * Synchronizes multiple external values into the store.
   * Each value must match its state key. Pass an exact known subset rather than a broad
   * `Partial<State>`, which may contain `undefined` for required state fields.
   *
   * Note that the while the values in `state` are updated immediately, the values returned
   * by `useState` are updated before the next render (similarly to React's `useState`).
   *
   * @param statePart An exact subset of state fields to synchronize. Unknown keys are not accepted.
   */
  useSyncedValues(statePart) {
    const store = this;
    if (true) {
      React33.useDebugValue(statePart, (p) => Object.keys(p));
      const keys = React33.useRef(Object.keys(statePart)).current;
      const nextKeys = Object.keys(statePart);
      if (keys.length !== nextKeys.length || keys.some((key, index) => key !== nextKeys[index])) {
        console.error("ReactStore.useSyncedValues expects the same prop keys on every render. Keys should be stable.");
      }
    }
    const dependencies = Object.values(statePart);
    useIsoLayoutEffect(() => {
      store.update(statePart);
    }, [store, ...dependencies]);
  }
  /**
   * Registers a controllable prop pair (`controlled`, `defaultValue`) for a specific key. If `controlled`
   * is non-undefined, the store's state at `key` is updated to match `controlled`.
   */
  useControlledProp(key, controlled) {
    React33.useDebugValue(key);
    const store = this;
    const isControlled = controlled !== void 0;
    useIsoLayoutEffect(() => {
      if (isControlled && !Object.is(store.state[key], controlled)) {
        store.setState({
          ...store.state,
          [key]: controlled
        });
      }
    }, [store, key, controlled, isControlled]);
    if (true) {
      const cache = this.controlledValues ?? (this.controlledValues = /* @__PURE__ */ new Map());
      if (!cache.has(key)) {
        cache.set(key, isControlled);
      }
      const previouslyControlled = cache.get(key);
      if (previouslyControlled !== void 0 && previouslyControlled !== isControlled) {
        console.error(`A component is changing the ${previouslyControlled ? "" : "un"}controlled state of ${key.toString()} to be ${previouslyControlled ? "un" : ""}controlled. Elements should not switch from uncontrolled to controlled (or vice versa).`);
      }
    }
  }
  /** Gets the current value from the store using a selector with the provided key.
   *
   * @param key Key of the selector to use.
   */
  select(key, a1, a2, a3) {
    const selector = this.selectors[key];
    return selector(this.state, a1, a2, a3);
  }
  /**
   * Returns a value from the store's state using a selector function.
   * Used to subscribe to specific parts of the state.
   * This methods causes a rerender whenever the selected state changes.
   *
   * @param key Key of the selector to use.
   */
  useState(key, a1, a2, a3) {
    React33.useDebugValue(key);
    return useStore(this, this.selectors[key], a1, a2, a3);
  }
  /**
   * Wraps a function with `useStableCallback` to ensure it has a stable reference
   * and assigns it to the context.
   *
   * @param key Key of the event callback. Must be a function in the context.
   * @param fn Function to assign.
   */
  useContextCallback(key, fn) {
    React33.useDebugValue(key);
    const stableFunction = useStableCallback(fn ?? NOOP);
    this.context[key] = stableFunction;
  }
  /**
   * Returns a stable setter function for a specific key in the store's state.
   * It's commonly used to pass as a ref callback to React elements.
   *
   * @param key Key of the state to set.
   */
  useStateSetter(key) {
    const ref = React33.useRef(void 0);
    if (ref.current === void 0) {
      ref.current = (value) => {
        this.set(key, value);
      };
    }
    return ref.current;
  }
  /**
   * Observes changes derived from the store's selectors and calls the listener when the selected value changes.
   *
   * @param key Key of the selector to observe.
   * @param listener Listener function called when the selector result changes.
   */
  observe(selector, listener) {
    let selectFn;
    if (typeof selector === "function") {
      selectFn = selector;
    } else {
      selectFn = this.selectors[selector];
    }
    let prevValue = selectFn(this.state);
    listener(prevValue, prevValue, this);
    return this.subscribe((nextState) => {
      const nextValue = selectFn(nextState);
      if (!Object.is(prevValue, nextValue)) {
        const oldValue = prevValue;
        prevValue = nextValue;
        listener(nextValue, oldValue, this);
      }
    });
  }
};

// node_modules/.pnpm/@base-ui+utils@0.6.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/utils/store/StoreInspector.mjs
var React34 = __toESM(require_react(), 1);
var ReactDOM4 = __toESM(require_react_dom(), 1);
var import_shim2 = __toESM(require_shim(), 1);
var import_jsx_runtime7 = __toESM(require_jsx_runtime(), 1);

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/utils/popups/NullStore.mjs
var NullStore = class extends ReactStore {
  constructor(state, context, selectors2) {
    super(Object.freeze(state), Object.freeze(context), selectors2);
  }
  setOpen() {
  }
  // `update`/`set`/`notifyAll` funnel through `setState` in the base `Store`, so overriding
  // `setState` alone would neutralize them today. They are overridden explicitly so the store stays
  // inert even if a future base-class change stops routing a mutator through `setState`.
  setState(_newState) {
  }
  update(_changes) {
  }
  set(_key, _value) {
  }
  notifyAll() {
  }
};

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/utils/popups/store.mjs
var React35 = __toESM(require_react(), 1);
var ReactDOM5 = __toESM(require_react_dom(), 1);

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/utils/popups/createEventEmitter.mjs
function createEventEmitter() {
  const map = /* @__PURE__ */ new Map();
  return {
    emit(event, data) {
      var _a2;
      (_a2 = map.get(event)) == null ? void 0 : _a2.forEach((listener) => listener(data));
    },
    on(event, listener) {
      if (!map.has(event)) {
        map.set(event, /* @__PURE__ */ new Set());
      }
      map.get(event).add(listener);
    },
    off(event, listener) {
      var _a2;
      (_a2 = map.get(event)) == null ? void 0 : _a2.delete(listener);
    }
  };
}

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/utils/popups/floating-root/dispatchOpenChange.mjs
function dispatchOpenChange(context, open5, newOpen, eventDetails, triggerChanged = false) {
  const event = eventDetails.event;
  if (!newOpen || !open5 || triggerChanged || // Prevent a pending hover-open from overwriting a click-open event, while allowing
  // click events to upgrade a hover-open.
  event != null && isClickLikeEvent(event)) {
    context.openEvent = newOpen ? event : void 0;
  }
  const details = {
    open: newOpen,
    reason: eventDetails.reason,
    nativeEvent: event,
    triggerElement: eventDetails.trigger
  };
  context.events.emit("openChange", details);
}

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/utils/popups/popupTriggerMap.mjs
var devElementIdsByMap;
function getDevElementIds(map) {
  devElementIdsByMap ?? (devElementIdsByMap = /* @__PURE__ */ new WeakMap());
  let elementIds = devElementIdsByMap.get(map);
  if (!elementIds) {
    elementIds = /* @__PURE__ */ new WeakMap();
    devElementIdsByMap.set(map, elementIds);
  }
  return elementIds;
}
var PopupTriggerMap = class {
  constructor() {
    __publicField(this, "idMap", /* @__PURE__ */ new Map());
  }
  /**
   * Adds a trigger element with the given ID.
   *
   * Note: The provided element is assumed to not be registered under multiple IDs.
   */
  add(id, element) {
    if (true) {
      const elementIds = getDevElementIds(this);
      const existingId = elementIds.get(element);
      if (existingId !== void 0 && existingId !== id) {
        throw new Error("Base UI: A trigger element cannot be registered under multiple IDs in PopupTriggerMap.");
      }
      const previousElement = this.idMap.get(id);
      if (previousElement !== void 0 && previousElement !== element) {
        elementIds.delete(previousElement);
      }
      elementIds.set(element, id);
    }
    this.idMap.set(id, element);
  }
  /**
   * Removes the trigger element with the given ID.
   */
  delete(id) {
    var _a2;
    if (true) {
      const element = this.idMap.get(id);
      if (element !== void 0) {
        (_a2 = devElementIdsByMap == null ? void 0 : devElementIdsByMap.get(this)) == null ? void 0 : _a2.delete(element);
      }
    }
    this.idMap.delete(id);
  }
  /**
   * Whether the given element is registered as a trigger.
   */
  hasElement(element) {
    for (const registered of this.idMap.values()) {
      if (registered === element) {
        return true;
      }
    }
    return false;
  }
  /**
   * Whether there is a registered trigger element matching the given predicate.
   */
  hasMatchingElement(predicate) {
    for (const element of this.idMap.values()) {
      if (predicate(element)) {
        return true;
      }
    }
    return false;
  }
  /**
   * Returns the trigger element associated with the given ID, or undefined if no such element exists.
   */
  getById(id) {
    return this.idMap.get(id);
  }
  /**
   * Returns an iterable of all registered trigger entries, where each entry is a tuple of [id, element].
   */
  entries() {
    return this.idMap.entries();
  }
  /**
   * Returns an iterable of all registered trigger elements.
   */
  elements() {
    return this.idMap.values();
  }
  /**
   * Returns the number of registered trigger elements.
   */
  get size() {
    return this.idMap.size;
  }
};

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/utils/popups/store.mjs
function createInitialPopupStoreState(defaultPopupId) {
  return {
    open: false,
    openProp: void 0,
    mounted: false,
    transitionStatus: void 0,
    defaultPopupId,
    triggerCount: 0,
    popupTree: null,
    popupNodeId: void 0,
    popupParentNodeId: null,
    preventUnmountingOnClose: false,
    payload: void 0,
    activeTriggerId: null,
    activeTriggerElement: null,
    anchorElement: null,
    openedWithoutTrigger: false,
    openChangeReason: null,
    triggerIdProp: void 0,
    popupElement: null,
    positionerElement: null,
    anchorOverride: null,
    activeTriggerProps: EMPTY_OBJECT,
    inactiveTriggerProps: EMPTY_OBJECT,
    popupProps: EMPTY_OBJECT
  };
}
function createPopupStoreContext() {
  return {
    popupRef: React35.createRef(),
    triggerElements: new PopupTriggerMap(),
    onOpenChange: void 0,
    onOpenChangeComplete: void 0,
    events: createEventEmitter()
  };
}
var activeTriggerIdSelector = (state) => state.triggerIdProp ?? state.activeTriggerId;
var openSelector = (state) => state.openProp ?? state.open;
var activeTriggerElementSelector = (state) => state.mounted ? state.activeTriggerElement : null;
var popupIdSelector = (state) => {
  var _a2;
  const popupId = ((_a2 = state.popupElement) == null ? void 0 : _a2.id) ?? state.defaultPopupId;
  return popupId || void 0;
};
function triggerOwnsOpenPopup(state, triggerId) {
  return triggerId !== void 0 && openSelector(state) && activeTriggerIdSelector(state) === triggerId;
}
function triggerOwnsOpenPopupOrIsOnlyTrigger(state, triggerId) {
  if (triggerOwnsOpenPopup(state, triggerId)) {
    return true;
  }
  return triggerId !== void 0 && openSelector(state) && activeTriggerIdSelector(state) == null && !state.openedWithoutTrigger && state.triggerCount === 1;
}
var popupStoreSelectors = {
  open: openSelector,
  mounted: (state) => state.mounted,
  // `open` is written synchronously on an open change; `mounted`/`transitionStatus` sync in a
  // layout effect. Match useTransitionStatus so a retained popup does not miss its starting phase.
  transitionStatus: (state) => openSelector(state) && !state.mounted ? "starting" : state.transitionStatus,
  triggerCount: (state) => state.triggerCount,
  popupTree: (state) => state.popupTree,
  popupNodeId: (state) => state.popupNodeId,
  popupParentNodeId: (state) => state.popupParentNodeId,
  preventUnmountingOnClose: (state) => state.preventUnmountingOnClose,
  payload: (state) => state.payload,
  activeTriggerId: activeTriggerIdSelector,
  activeTriggerElement: activeTriggerElementSelector,
  popupId: popupIdSelector,
  /**
   * Whether the trigger with the given ID was used to open the popup.
   */
  isTriggerActive: (state, triggerId) => triggerId !== void 0 && activeTriggerIdSelector(state) === triggerId,
  /**
   * Whether the popup is open and was activated by a trigger with the given ID.
   */
  isOpenedByTrigger: triggerOwnsOpenPopup,
  /**
   * Whether the popup is mounted and was activated by a trigger with the given ID.
   */
  isMountedByTrigger: (state, triggerId) => triggerId !== void 0 && activeTriggerIdSelector(state) === triggerId && state.mounted,
  triggerProps: (state, isActive) => isActive ? state.activeTriggerProps : state.inactiveTriggerProps,
  /**
   * Popup id for the trigger that currently owns the open popup.
   */
  triggerPopupId: (state, triggerId) => triggerOwnsOpenPopupOrIsOnlyTrigger(state, triggerId) ? popupIdSelector(state) : void 0,
  popupProps: (state) => state.popupProps,
  popupElement: (state) => state.popupElement,
  // A `keepMounted` positioner is reported while the popup is closed, but not while an opening
  // popup is still hidden: the interaction hooks would otherwise try to focus or measure it before
  // it shows.
  positionerElement: (state) => openSelector(state) && !state.mounted ? null : state.positionerElement,
  // Reads of the interaction hooks' store (`PopupInteractionStore`).
  defaultPopupId: (state) => state.defaultPopupId,
  anchorElement: (state) => state.anchorElement,
  anchor: (state) => state.anchorOverride ?? activeTriggerElementSelector(state)
};
function syncAnchorState(previous, next) {
  const previousAnchor = activeTriggerElementSelector(previous);
  const nextAnchor = activeTriggerElementSelector(next);
  if (previousAnchor === nextAnchor) {
    return next;
  }
  const followsAnchor = next.anchorOverride === previous.anchorOverride && previous.anchorOverride === previousAnchor;
  return {
    ...next,
    anchorElement: nextAnchor ?? next.anchorElement,
    anchorOverride: followsAnchor ? nextAnchor : next.anchorOverride
  };
}
function createPopupOpenState(state, open5, trigger, preventUnmountOnClose) {
  const preventUnmountingOnClose = !open5 && (state.preventUnmountingOnClose || preventUnmountOnClose);
  const triggerId = (trigger == null ? void 0 : trigger.id) ?? null;
  let activeTriggerId = activeTriggerIdSelector(state);
  let activeTriggerElement = state.activeTriggerElement;
  if (open5 || triggerId && trigger !== state.activeTriggerElement) {
    activeTriggerId = triggerId;
    activeTriggerElement = trigger ?? null;
  }
  return {
    open: open5,
    preventUnmountingOnClose,
    activeTriggerId,
    activeTriggerElement,
    // An open request without a trigger (a handle's `open(null)` or `openWithPayload()`) must not
    // be reassociated with a lone registered trigger later on. Controlled and default opens never
    // pass through here, so they keep claiming a lone trigger. A close request keeps the flag: a
    // controlled root may decline it and stay open, so the Root clears the flag only once the
    // popup is effectively closed.
    openedWithoutTrigger: open5 ? trigger == null : state.openedWithoutTrigger
  };
}
var BasePopupStore = class extends ReactStore {
  constructor() {
    super(...arguments);
    // Replaced on every open, so a close can tell whether the popup has opened again since.
    __publicField(this, "openSession", {});
    // The `open` prop the store last applied, starting with the one it was created with.
    __publicField(this, "appliedOpenProp", this.state.openProp);
    __publicField(this, "setOpen", (nextOpen, eventDetails) => {
      var _a2, _b;
      const details = eventDetails;
      if (!nextOpen && !this.state.open && !this.state.openProp) {
        this.context.events.emit("droppedClose", void 0);
        return;
      }
      if (this.isOpenChangeIgnored(nextOpen, details)) {
        return;
      }
      if (!nextOpen && details.trigger == null) {
        const closeTrigger = this.getCloseTrigger();
        details.trigger = (closeTrigger == null ? void 0 : closeTrigger.isConnected) ? closeTrigger : void 0;
      }
      let preventUnmountOnClose = false;
      let closeSession;
      details.preventUnmountOnClose = () => {
        preventUnmountOnClose = true;
        if (closeSession === this.openSession) {
          this.set("preventUnmountingOnClose", true);
        }
      };
      (_b = (_a2 = this.context).onOpenChange) == null ? void 0 : _b.call(_a2, nextOpen, details);
      if (details.isCanceled) {
        return;
      }
      dispatchOpenChange(this.context, popupStoreSelectors.open(this.state), nextOpen, details, details.trigger != null && details.trigger !== this.state.activeTriggerElement);
      const extraState = this.prepareOpenChange(nextOpen, details);
      const commit = () => {
        this.update({
          ...extraState,
          ...createPopupOpenState(this.state, nextOpen, details.trigger, preventUnmountOnClose),
          openChangeReason: details.reason
        });
      };
      if (!nextOpen) {
        closeSession = this.openSession;
      }
      if (this.isCommittedSynchronously(details)) {
        ReactDOM5.flushSync(commit);
      } else {
        commit();
      }
    });
  }
  setState(newState) {
    if (!openSelector(this.state) && openSelector(newState)) {
      this.openSession = {};
    }
    super.setState(this.anchorsToActiveTrigger() ? syncAnchorState(this.state, newState) : newState);
  }
  /**
   * Whether the popup anchors to the trigger that opened it. A store that keeps its anchor in
   * `anchorElement` itself turns this off.
   */
  anchorsToActiveTrigger() {
    return true;
  }
  /**
   * Clears the anchor element and the anchor override. The trigger and positioner elements come
   * from the popup's own state, so they stay.
   */
  clearPositioning() {
    this.update({
      anchorElement: null,
      anchorOverride: null
    });
  }
  /**
   * Returns whether to drop an open change before `onOpenChange` hears about it.
   */
  isOpenChangeIgnored(_nextOpen, _eventDetails) {
    return false;
  }
  /**
   * Returns the trigger to report for a close request that carries none: the trigger the popup is
   * open from.
   */
  getCloseTrigger() {
    const activeTriggerId = activeTriggerIdSelector(this.state);
    if (activeTriggerId == null) {
      return void 0;
    }
    return this.context.triggerElements.getById(activeTriggerId) ?? activeTriggerElementSelector(this.state);
  }
  /**
   * Runs the store's own side effects for an accepted open change and returns the state to commit
   * with it.
   */
  prepareOpenChange(_nextOpen, _eventDetails) {
    return {};
  }
  /**
   * Applies the controlled `open` prop. A prop that matches the last request is the parent
   * accepting it, so what the request committed stays. Any other change of the prop comes from the
   * parent alone: it drops the request and what the store keeps about it, such as why its
   * transition is instant. The prop a popup mounts with is not a change.
   */
  applyOpenProp(openProp) {
    const changed = openProp !== this.appliedOpenProp;
    this.appliedOpenProp = openProp;
    if (openProp === void 0 || openProp === this.state.open) {
      return;
    }
    this.update({
      ...changed ? this.prepareOpenPropChange() : void 0,
      ...openProp ? void 0 : {
        open: false
      }
    });
  }
  /**
   * Returns the state to reset when the `open` prop changes the popup without a matching request.
   */
  prepareOpenPropChange() {
    return {};
  }
  /**
   * Returns whether to commit an open change synchronously. Hover changes are, so
   * `node.getAnimations()` sees the new state.
   */
  isCommittedSynchronously(eventDetails) {
    return eventDetails.reason === reason_parts_exports.triggerHover;
  }
  /**
   * Clears what the open session left behind once the popup has finished closing and unmounted.
   */
  resetOnUnmount() {
    const unmountState = {
      mounted: false,
      preventUnmountingOnClose: false
    };
    if (!this.state.open) {
      unmountState.activeTriggerId = null;
      unmountState.activeTriggerElement = null;
    }
    this.update({
      ...this.prepareUnmount(),
      ...unmountState
    });
  }
  /**
   * Runs the store's own cleanup once the popup has unmounted and returns the state to reset with
   * it.
   */
  prepareUnmount() {
    return {};
  }
};

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/dialog/store/DialogStore.mjs
var selectors = {
  ...popupStoreSelectors,
  modal: (state) => state.modal,
  nested: (state) => state.nested,
  nestedOpenDialogCount: (state) => state.nestedOpenDialogCount,
  nestedOpenDrawerCount: (state) => state.nestedOpenDrawerCount,
  disablePointerDismissal: (state) => state.disablePointerDismissal,
  openMethod: (state) => state.openMethod,
  descriptionElementId: (state) => state.descriptionElementId,
  titleElementId: (state) => state.titleElementId,
  viewportElement: (state) => state.viewportElement,
  role: (state) => state.role,
  // Dialogs aren't anchored, so their popup acts as their positioner.
  positionerElement: (state) => state.popupElement
};
var DialogStore = class extends BasePopupStore {
  constructor(initialState, defaultPopupId) {
    super(createInitialState(initialState, defaultPopupId), createInitialContext(), selectors);
  }
};
function createNullDialogStore() {
  return new NullStore(createInitialState(void 0), createInitialContext(), selectors);
}
function createInitialState(initialState, defaultPopupId) {
  return {
    ...createInitialPopupStoreState(defaultPopupId),
    modal: true,
    disablePointerDismissal: false,
    viewportElement: null,
    descriptionElementId: void 0,
    titleElementId: void 0,
    openMethod: null,
    nested: false,
    nestedOpenDialogCount: 0,
    nestedOpenDrawerCount: 0,
    role: "dialog",
    ...initialState
  };
}
function createInitialContext() {
  return {
    ...createPopupStoreContext(),
    backdropRef: React36.createRef(),
    internalBackdropRef: React36.createRef(),
    outsidePressEnabledRef: {
      current: true
    }
  };
}

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/utils/popups/popupRoot.mjs
var React40 = __toESM(require_react(), 1);

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/utils/popups/tree/PopupTree.mjs
var React37 = __toESM(require_react(), 1);
var import_jsx_runtime8 = __toESM(require_jsx_runtime(), 1);
var PopupTreeNodeContext = React37.createContext(void 0);
if (true) PopupTreeNodeContext.displayName = "PopupTreeNodeContext";
var PopupTreeContext = React37.createContext(null);
if (true) PopupTreeContext.displayName = "PopupTreeContext";
var usePopupParentNodeId = () => React37.useContext(PopupTreeNodeContext) || null;
var usePopupTree = () => React37.useContext(PopupTreeContext);

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/internals/useUnmountAfterClose.mjs
var React39 = __toESM(require_react(), 1);

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/internals/useTransitionStatus.mjs
var React38 = __toESM(require_react(), 1);
function useTransitionStatus(open5, enableIdleState = false, deferEndingState = false, animateInitialOpen) {
  const [transitionStatus, setTransitionStatus] = React38.useState(open5 && enableIdleState ? "idle" : void 0);
  const [mounted, setMounted] = React38.useState(open5 && !animateInitialOpen);
  if (open5 && !mounted) {
    setMounted(true);
    setTransitionStatus("starting");
  }
  if (!open5 && mounted && transitionStatus !== "ending" && !deferEndingState) {
    setTransitionStatus("ending");
  }
  if (!open5 && !mounted && transitionStatus === "ending") {
    setTransitionStatus(void 0);
  }
  useIsoLayoutEffect(() => {
    if (!open5 && mounted && transitionStatus !== "ending" && deferEndingState) {
      const frame = AnimationFrame.request(() => {
        setTransitionStatus("ending");
      });
      return () => {
        AnimationFrame.cancel(frame);
      };
    }
    return void 0;
  }, [open5, mounted, transitionStatus, deferEndingState]);
  useIsoLayoutEffect(() => {
    if (!open5 || enableIdleState || transitionStatus === void 0) {
      return void 0;
    }
    const frame = AnimationFrame.request(() => {
      setTransitionStatus(void 0);
    });
    return () => {
      AnimationFrame.cancel(frame);
    };
  }, [enableIdleState, open5, transitionStatus]);
  useIsoLayoutEffect(() => {
    if (!open5 || !enableIdleState) {
      return void 0;
    }
    if (mounted && transitionStatus !== "idle") {
      setTransitionStatus("starting");
    }
    const frame = AnimationFrame.request(() => {
      setTransitionStatus("idle");
    });
    return () => {
      AnimationFrame.cancel(frame);
    };
  }, [enableIdleState, open5, mounted, transitionStatus]);
  return {
    mounted,
    setMounted,
    transitionStatus
  };
}

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/internals/useUnmountAfterClose.mjs
function useUnmountAfterClose(parameters) {
  const {
    open: open5,
    ref,
    preventUnmountOnClose,
    setPreventUnmountOnClose: setPreventUnmountOnCloseParam,
    onUnmount,
    animateInitialOpen,
    subscribeToAttach
  } = parameters;
  const setPreventUnmountOnClose = useStableCallback(setPreventUnmountOnCloseParam);
  const {
    mounted,
    setMounted,
    transitionStatus
  } = useTransitionStatus(open5, false, false, animateInitialOpen);
  const preventUnmountingOnClose = open5 ? false : preventUnmountOnClose;
  useIsoLayoutEffect(() => {
    if (open5) {
      setPreventUnmountOnClose(false);
    }
  }, [open5, setPreventUnmountOnClose]);
  const mountedRef = React39.useRef(mounted);
  const [unmountRequest, setUnmountRequest] = React39.useState(0);
  const unmountRequestRef = React39.useRef(0);
  const pendingUnmountRef = React39.useRef(null);
  let unmountedInCommit = false;
  const unmount = () => {
    unmountedInCommit = true;
    mountedRef.current = false;
    setMounted(false);
    onUnmount();
  };
  useIsoLayoutEffect(() => {
    if (!unmountedInCommit) {
      mountedRef.current = mounted;
    }
    if (pendingUnmountRef.current !== null && pendingUnmountRef.current <= unmountRequest) {
      pendingUnmountRef.current = null;
      if (!open5 && mountedRef.current) {
        unmount();
      }
    }
  });
  const forceUnmount = useStableCallback(() => {
    if (!mountedRef.current) {
      return;
    }
    if (open5) {
      unmountRequestRef.current += 1;
      pendingUnmountRef.current = unmountRequestRef.current;
      setUnmountRequest(unmountRequestRef.current);
      return;
    }
    unmount();
  });
  const waitsForClose = mounted && !open5 && !preventUnmountingOnClose;
  const [attachCount, setAttachCount] = React39.useState(0);
  React39.useEffect(() => {
    if (!waitsForClose || ref.current != null || !subscribeToAttach) {
      return void 0;
    }
    const unsubscribe = subscribeToAttach(() => {
      if (ref.current != null) {
        unsubscribe();
        setAttachCount((count) => count + 1);
      }
    });
    return unsubscribe;
  }, [waitsForClose, ref, subscribeToAttach]);
  useOpenChangeComplete({
    enabled: waitsForClose,
    open: open5,
    ref,
    restartKey: attachCount,
    onComplete() {
      if (!open5) {
        forceUnmount();
      }
    }
  });
  return {
    mounted,
    transitionStatus,
    preventUnmountingOnClose,
    forceUnmount
  };
}

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/utils/popups/popupRoot.mjs
var import_jsx_runtime9 = __toESM(require_jsx_runtime(), 1);
function usePopupRoot(props, createStore, options = {}) {
  const defaultPopupId = useId();
  return usePopupRootWithPopupId(props, createStore, defaultPopupId, options);
}
function usePopupRootWithPopupId(props, createStore, defaultPopupId, options) {
  const {
    open: openProp,
    defaultOpen = false,
    triggerId: triggerIdProp,
    defaultTriggerId = null
  } = props;
  const {
    closeOnActiveTriggerUnmount = false,
    animateInitialOpen = false,
    disabled: disabled4 = false,
    ownsTreeNode
  } = options;
  const store = usePopupRootStore((initialPopupId) => createStore({
    open: defaultOpen,
    openProp,
    activeTriggerId: defaultTriggerId,
    triggerIdProp
  }, initialPopupId), defaultPopupId, ownsTreeNode);
  const transitionOpen = usePopupRootOpenState(store, props, disabled4);
  store.useControlledProp("triggerIdProp", triggerIdProp);
  const openState = store.useState("open");
  const open5 = !disabled4 && openState;
  const mounted = store.useState("mounted");
  const payload = store.useState("payload");
  useImplicitActiveTrigger(store, {
    closeOnActiveTriggerUnmount
  });
  const transitionStatus = usePopupRootTransitions(store, transitionOpen, props, animateInitialOpen);
  return {
    store,
    open: open5,
    mounted,
    payload,
    transitionStatus
  };
}
function usePopupRootOpenState(store, props, disabled4) {
  const {
    open: openProp,
    onOpenChange,
    onOpenChangeComplete
  } = props;
  store.useControlledProp("openProp", openProp);
  store.useContextCallback("onOpenChange", onOpenChange);
  store.useContextCallback("onOpenChangeComplete", onOpenChangeComplete);
  const openState = store.useState("open");
  return !disabled4 && (openProp ?? openState);
}
function usePopupRootTransitions(store, open5, props, animateInitialOpen, popupRef) {
  const {
    forceUnmount,
    transitionStatus
  } = useOpenStateTransitions(open5, store, props.open, animateInitialOpen, popupRef);
  React40.useImperativeHandle(props.actionsRef, () => ({
    unmount: forceUnmount,
    close: () => store.setOpen(false, createChangeEventDetails(reason_parts_exports.imperativeAction))
  }), [forceUnmount, store]);
  return transitionStatus;
}
function renderPopupRootChildren(parameters) {
  const {
    store,
    handle,
    interactions,
    children,
    payload
  } = parameters;
  return (0, import_jsx_runtime9.jsxs)(React40.Fragment, {
    children: [handle && (0, import_jsx_runtime9.jsx)(PopupHandleAttachment, {
      handle,
      store
    }), interactions, typeof children === "function" ? children({
      payload
    }) : children]
  });
}
function usePopupRootStore(createStore, defaultPopupId, ownsTreeNode) {
  const popupTree = usePopupTree();
  const popupParentNodeId = usePopupParentNodeId();
  const generatedNodeId = useId();
  const popupNodeId = ownsTreeNode ? generatedNodeId : void 0;
  const store = useRefWithInit(() => {
    const createdStore = createStore(defaultPopupId);
    createdStore.update({
      popupTree,
      popupNodeId,
      popupParentNodeId
    });
    return createdStore;
  }).current;
  store.useSyncedValue("defaultPopupId", defaultPopupId);
  store.useSyncedValues({
    popupTree,
    popupNodeId,
    popupParentNodeId
  });
  return store;
}
function PopupHandleAttachment({
  handle,
  store
}) {
  useIsoLayoutEffect(() => {
    return handle.attachStore(store);
  }, [handle, store]);
  return null;
}
function useImplicitActiveTrigger(store, options = {}) {
  const {
    closeOnActiveTriggerUnmount = false
  } = options;
  const resolvedActiveTriggerIdRef = React40.useRef(null);
  const open5 = store.useState("open");
  const reactiveTriggerCount = store.useState("triggerCount");
  const activeTriggerId = store.useState("activeTriggerId");
  const reactiveActiveTriggerElement = store.useState("activeTriggerElement");
  useIsoLayoutEffect(() => {
    if (!open5) {
      resolvedActiveTriggerIdRef.current = null;
      store.set("triggerCount", 0);
      store.set("openedWithoutTrigger", false);
      return;
    }
    const triggerCount = store.context.triggerElements.size;
    const stateUpdates = {
      triggerCount
    };
    const currentActiveTriggerId = store.select("activeTriggerId");
    let lostActiveTriggerId = null;
    if (currentActiveTriggerId) {
      const activeTriggerElement = store.context.triggerElements.getById(currentActiveTriggerId);
      if (!activeTriggerElement) {
        for (const [triggerId, triggerElement] of store.context.triggerElements.entries()) {
          if (triggerElement === store.state.activeTriggerElement) {
            stateUpdates.activeTriggerId = triggerId;
            stateUpdates.activeTriggerElement = triggerElement;
            resolvedActiveTriggerIdRef.current = triggerId;
            break;
          }
        }
        if (stateUpdates.activeTriggerId === void 0) {
          if (resolvedActiveTriggerIdRef.current === currentActiveTriggerId) {
            lostActiveTriggerId = currentActiveTriggerId;
          } else {
            resolvedActiveTriggerIdRef.current = null;
          }
        }
      } else {
        resolvedActiveTriggerIdRef.current = currentActiveTriggerId;
        if (activeTriggerElement !== store.state.activeTriggerElement) {
          stateUpdates.activeTriggerElement = activeTriggerElement;
        }
      }
    } else {
      resolvedActiveTriggerIdRef.current = null;
    }
    if (!lostActiveTriggerId && !currentActiveTriggerId && !store.state.openedWithoutTrigger && triggerCount === 1) {
      const iteratorResult = store.context.triggerElements.entries().next();
      if (!iteratorResult.done) {
        const [implicitTriggerId, implicitTriggerElement] = iteratorResult.value;
        stateUpdates.activeTriggerId = implicitTriggerId;
        stateUpdates.activeTriggerElement = implicitTriggerElement;
        resolvedActiveTriggerIdRef.current = implicitTriggerId;
      }
    }
    store.update(stateUpdates);
    if (lostActiveTriggerId) {
      if (closeOnActiveTriggerUnmount) {
        queueMicrotask(() => {
          if (store.select("open") && store.select("activeTriggerId") === lostActiveTriggerId && !store.context.triggerElements.getById(lostActiveTriggerId)) {
            const eventDetails = createChangeEventDetails(reason_parts_exports.none);
            store.setOpen(false, eventDetails);
            if (!eventDetails.isCanceled) {
              store.update({
                activeTriggerId: null,
                activeTriggerElement: null
              });
            }
          }
        });
      }
    }
  }, [open5, store, reactiveTriggerCount, activeTriggerId, reactiveActiveTriggerElement, closeOnActiveTriggerUnmount]);
}
function useOpenStateTransitions(open5, store, openProp, animateInitialOpen, popupRef = store.context.popupRef) {
  useIsoLayoutEffect(() => {
    store.applyOpenProp(openProp);
  }, [openProp, store]);
  const {
    mounted,
    transitionStatus,
    forceUnmount
  } = useUnmountAfterClose({
    open: open5,
    ref: popupRef,
    // The popup part writes its element to the store as it attaches.
    subscribeToAttach: store.subscribe,
    preventUnmountOnClose: store.useState("preventUnmountingOnClose"),
    setPreventUnmountOnClose: (preventUnmountOnClose) => store.set("preventUnmountingOnClose", preventUnmountOnClose),
    animateInitialOpen,
    onUnmount() {
      var _a2, _b;
      store.resetOnUnmount();
      (_b = (_a2 = store.context).onOpenChangeComplete) == null ? void 0 : _b.call(_a2, false);
    }
  });
  useRefWithInit(() => {
    store.set("mounted", mounted);
    return null;
  });
  store.useSyncedValues({
    mounted,
    transitionStatus
  });
  return {
    forceUnmount,
    transitionStatus
  };
}
function usePopupRootSync(store, open5) {
  useIsoLayoutEffect(() => {
    if (!open5) {
      store.set("openMethod", null);
    }
  }, [open5, store]);
  useIsoLayoutEffect(() => () => {
    store.set("openMethod", null);
  }, [store]);
}

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/dialog/root/useRenderDialogRoot.mjs
var import_jsx_runtime10 = __toESM(require_jsx_runtime(), 1);
function useRenderDialogRoot(mode, props) {
  const {
    children,
    disablePointerDismissal: disablePointerDismissalProp = false,
    modal: modalProp = true,
    handle
  } = props;
  const isDrawer = mode === "drawer";
  const isAlertDialog = mode === "alert-dialog";
  const modal = isAlertDialog ? true : modalProp;
  const disablePointerDismissal = isAlertDialog || disablePointerDismissalProp;
  const role = isAlertDialog ? "alertdialog" : "dialog";
  const parentStore = useDialogRootContext(true);
  const nested3 = parentStore != null;
  const rootState = {
    modal,
    disablePointerDismissal,
    nested: nested3,
    role
  };
  const {
    store,
    open: open5,
    mounted,
    payload
  } = usePopupRoot(props, (initialState, defaultPopupId) => new DialogStore({
    ...initialState,
    ...rootState
  }, defaultPopupId));
  store.useSyncedValues(rootState);
  usePopupRootSync(store, open5);
  const shouldRenderInteractions = open5 || mounted || handle != null;
  return (0, import_jsx_runtime10.jsx)(DialogRootContext.Provider, {
    value: store,
    children: renderPopupRootChildren({
      store,
      handle,
      interactions: shouldRenderInteractions && (0, import_jsx_runtime10.jsx)(DialogInteractions, {
        store,
        parentContext: parentStore == null ? void 0 : parentStore.context,
        isDrawer
      }),
      children,
      payload
    })
  });
}

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/dialog/root/DialogRoot.mjs
var DialogRoot = fastComponent(function DialogRoot2(props) {
  return useRenderDialogRoot("dialog", props);
});
if (true) DialogRoot.displayName = "DialogRoot";

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/dialog/viewport/DialogViewport.mjs
var React42 = __toESM(require_react(), 1);
var DialogViewport = React42.forwardRef(function DialogViewport2(componentProps, forwardedRef) {
  const {
    render,
    className,
    style,
    children,
    ...elementProps
  } = componentProps;
  const keepMounted = useDialogPortalContext();
  const store = useDialogRootContext();
  const open5 = store.useState("open");
  const nested3 = store.useState("nested");
  const transitionStatus = store.useState("transitionStatus");
  const nestedOpenDialogCount = store.useState("nestedOpenDialogCount");
  const mounted = store.useState("mounted");
  const setViewportElement = store.useStateSetter("viewportElement");
  const nestedDialogOpen3 = nestedOpenDialogCount > 0;
  const state = {
    open: open5,
    nested: nested3,
    transitionStatus,
    nestedDialogOpen: nestedDialogOpen3
  };
  return useRenderElement("div", componentProps, {
    enabled: keepMounted || mounted,
    state,
    ref: [forwardedRef, setViewportElement],
    stateAttributesMapping: dialogStateAttributesMapping,
    props: [{
      role: "presentation",
      hidden: !mounted,
      style: {
        pointerEvents: !open5 ? "none" : void 0
      },
      children
    }, elementProps]
  });
});
if (true) DialogViewport.displayName = "DialogViewport";

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/dialog/title/DialogTitle.mjs
var React43 = __toESM(require_react(), 1);
var DialogTitle = React43.forwardRef(function DialogTitle2(componentProps, forwardedRef) {
  const {
    render,
    className,
    style,
    id: idProp,
    ...elementProps
  } = componentProps;
  const store = useDialogRootContext();
  const setTitleId = useStoreIdSetter(store, "titleElementId");
  const id = useRegisteredLabelId(componentProps, setTitleId);
  return useRenderElement("h2", componentProps, {
    ref: forwardedRef,
    props: [{
      id
    }, elementProps]
  });
});
if (true) DialogTitle.displayName = "DialogTitle";

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/dialog/trigger/DialogTrigger.mjs
var React49 = __toESM(require_react(), 1);

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/utils/popups/usePopupHandleStore.mjs
var React44 = __toESM(require_react(), 1);
var import_shim3 = __toESM(require_shim(), 1);
function usePopupHandleStore(handle) {
  const subscribe = React44.useCallback((listener) => {
    if (handle === void 0) {
      return NOOP;
    }
    return handle.subscribeStore(listener);
  }, [handle]);
  const getSnapshot = React44.useCallback(() => {
    return handle === void 0 ? void 0 : handle.store;
  }, [handle]);
  return (0, import_shim3.useSyncExternalStore)(subscribe, getSnapshot, () => handle == null ? void 0 : handle.serverStore);
}

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/utils/popups/interactions/useClick.mjs
var React45 = __toESM(require_react(), 1);
function useClick(store, props = {}) {
  const {
    enabled = true,
    event: eventOption = "click",
    toggle = true,
    ignoreMouse = false,
    stickIfOpen = true,
    touchOpenDelay = 0,
    reason = reason_parts_exports.triggerPress
  } = props;
  const storeContext = store.context;
  const pointerTypeRef = React45.useRef(void 0);
  const frame = useAnimationFrame();
  const touchOpenTimeout = useTimeout();
  const reference = React45.useMemo(() => {
    function setOpenWithTouchDelay(nextOpen, nativeEvent, target, pointerType) {
      const details = createChangeEventDetails(reason, nativeEvent, target);
      if (nextOpen && pointerType === "touch" && touchOpenDelay > 0) {
        touchOpenTimeout.start(touchOpenDelay, () => {
          store.setOpen(true, details);
        });
      } else {
        store.setOpen(nextOpen, details);
      }
    }
    function getNextOpen(open5, currentTarget, isClickLikeOpenEvent) {
      const openEvent = storeContext.openEvent;
      const hasClickedOnInactiveTrigger = store.select("anchorElement") !== currentTarget;
      if (open5 && hasClickedOnInactiveTrigger) {
        return true;
      }
      if (!open5) {
        return true;
      }
      if (!toggle) {
        return true;
      }
      if (openEvent && (typeof stickIfOpen === "function" ? stickIfOpen() : stickIfOpen)) {
        return !isClickLikeOpenEvent(openEvent.type);
      }
      return false;
    }
    return {
      onPointerDown(event) {
        pointerTypeRef.current = isMouseLikePointerType(event.pointerType, true) && isVirtualPointerEvent(event.nativeEvent) ? "virtual" : event.pointerType;
      },
      onMouseDown(event) {
        const pointerType = pointerTypeRef.current;
        const nativeEvent = event.nativeEvent;
        const open5 = store.select("open");
        if (event.button !== 0 || eventOption === "click" || isMouseLikePointerType(pointerType, true) && ignoreMouse) {
          return;
        }
        const nextOpen = getNextOpen(open5, event.currentTarget, (openEventType) => openEventType === "click" || openEventType === "mousedown");
        const target = getTarget(nativeEvent);
        const isTypeable = isTypeableElement(target);
        if (isTypeable || pointerType === "virtual") {
          const pressedElement = isTypeable ? target : event.currentTarget;
          if (!open5 && !isTypeable && !event.defaultPrevented) {
            pressedElement.focus({
              preventScroll: true
            });
          }
          setOpenWithTouchDelay(nextOpen, nativeEvent, pressedElement, pointerType);
          return;
        }
        const eventCurrentTarget = event.currentTarget;
        frame.request(() => {
          setOpenWithTouchDelay(nextOpen, nativeEvent, eventCurrentTarget, pointerType);
        });
      },
      onClick(event) {
        if (eventOption === "mousedown-only") {
          return;
        }
        const pointerType = pointerTypeRef.current;
        if (eventOption === "mousedown" && pointerType) {
          pointerTypeRef.current = void 0;
          return;
        }
        if (isMouseLikePointerType(pointerType, true) && ignoreMouse) {
          return;
        }
        const open5 = store.select("open");
        const nextOpen = getNextOpen(open5, event.currentTarget, (openEventType) => openEventType === "click" || openEventType === "mousedown" || openEventType === "keydown" || openEventType === "keyup");
        setOpenWithTouchDelay(nextOpen, event.nativeEvent, event.currentTarget, pointerType);
      },
      onKeyDown() {
        pointerTypeRef.current = void 0;
      }
    };
  }, [storeContext, eventOption, ignoreMouse, reason, store, stickIfOpen, toggle, frame, touchOpenTimeout, touchOpenDelay]);
  return React45.useMemo(() => enabled ? {
    reference
  } : EMPTY_OBJECT, [enabled, reference]);
}

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/utils/popups/interactions/useOpenInteractionType.mjs
var React48 = __toESM(require_react(), 1);

// node_modules/.pnpm/@base-ui+utils@0.6.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/utils/useEnhancedClickHandler.mjs
var React46 = __toESM(require_react(), 1);
function useEnhancedClickHandler(handler) {
  const lastClickInteractionTypeRef = React46.useRef("");
  const handlePointerDown = React46.useCallback((event) => {
    if (event.defaultPrevented) {
      return;
    }
    lastClickInteractionTypeRef.current = event.pointerType;
    handler(event, event.pointerType);
  }, [handler]);
  const handleClick = React46.useCallback((event) => {
    if (event.detail === 0) {
      handler(event, "keyboard");
      return;
    }
    if ("pointerType" in event) {
      handler(event, event.pointerType);
    } else {
      handler(event, lastClickInteractionTypeRef.current);
    }
    lastClickInteractionTypeRef.current = "";
  }, [handler]);
  return {
    onClick: handleClick,
    onPointerDown: handlePointerDown
  };
}

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/internals/useValueChanged.mjs
var React47 = __toESM(require_react(), 1);

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/utils/popups/interactions/useOpenInteractionType.mjs
function useOpenMethodTriggerProps(open5, setOpenMethod) {
  const handleTriggerClick = useStableCallback((_, interactionType) => {
    const isOpen = typeof open5 === "function" ? open5() : open5;
    if (!isOpen) {
      setOpenMethod(interactionType || // On iOS Safari, the hitslop around touch targets means tapping outside an element's
      // bounds does not fire `pointerdown` but does fire `mousedown`. The `interactionType`
      // will be "" in that case.
      (parts_exports.os.ios ? "touch" : ""));
    }
  });
  const {
    onClick,
    onPointerDown
  } = useEnhancedClickHandler(handleTriggerClick);
  return React48.useMemo(() => ({
    onClick,
    onPointerDown
  }), [onClick, onPointerDown]);
}

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/dialog/trigger/DialogTrigger.mjs
var DialogTrigger = fastComponentRef(function DialogTrigger2(componentProps, forwardedRef) {
  const {
    render,
    className,
    style,
    disabled: disabled4 = false,
    nativeButton = true,
    id: idProp,
    payload,
    handle,
    ...elementProps
  } = componentProps;
  const dialogRootStore = useDialogRootContext(true);
  const handleStore = usePopupHandleStore(handle);
  const store = handleStore ?? dialogRootStore;
  if (!store) {
    throw new Error(true ? formatErrorMessage_default(79, "<Dialog.Trigger> must be used within <Dialog.Root> or provided with a handle.") : formatErrorMessage_default(79));
  }
  const thisTriggerId = useBaseUiId(idProp);
  const isOpenedByThisTrigger = store.useState("isOpenedByTrigger", thisTriggerId);
  const popupId = store.useState("triggerPopupId", thisTriggerId);
  const triggerElementRef = React49.useRef(null);
  const {
    registerTrigger,
    isMountedByThisTrigger
  } = useTriggerDataForwarding(thisTriggerId, triggerElementRef, store, {
    payload
  });
  const {
    getButtonProps,
    buttonRef
  } = useButton({
    disabled: disabled4,
    native: nativeButton
  });
  const click = useClick(store);
  const interactionTypeProps = useOpenMethodTriggerProps(() => store.select("open"), (interactionType) => {
    store.set("openMethod", interactionType);
  });
  const state = {
    disabled: disabled4,
    open: isOpenedByThisTrigger
  };
  const rootTriggerProps = store.useState("triggerProps", isMountedByThisTrigger);
  return useRenderElement("button", componentProps, {
    state,
    ref: [buttonRef, forwardedRef, registerTrigger, triggerElementRef],
    props: [click.reference, rootTriggerProps, interactionTypeProps, {
      [CLICK_TRIGGER_IDENTIFIER]: "",
      id: thisTriggerId,
      "aria-haspopup": "dialog",
      "aria-expanded": isOpenedByThisTrigger,
      "aria-controls": popupId
    }, elementProps, getButtonProps],
    stateAttributesMapping: triggerOpenStateMapping
  });
});
if (true) DialogTrigger.displayName = "DialogTrigger";

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/utils/popups/popupHandle.mjs
var BasePopupHandle = class {
  /**
   * Creates a handle backed by the store used while no root is attached.
   *
   * @param fallbackStore Inert, closed store handed to detached triggers while no root is attached,
   * so they can render and register without a mounted root. Triggers register into whichever store
   * `store` currently resolves to, so while detached they live in this store's trigger map and
   * migrate themselves to the root's store (and back) as it attaches/detaches.
   * @param componentName Component name used to prefix dev warnings, e.g. `'Menu'` produces
   * `MenuHandle.open()` in warning text.
   * @param throwOnMissingTrigger Whether `open(triggerId)` throws when no trigger with that id is
   * registered. Anchored popups (Menu, Popover, Tooltip, PreviewCard) need a trigger to anchor to,
   * so they throw; Dialog is not anchored and instead opens unassociated with a dev warning.
   */
  constructor(fallbackStore, componentName, throwOnMissingTrigger = true) {
    /**
     * Stores of every root currently using this handle, in attach order. A handle is meant to be used
     * by a single mounted root, but roots can transiently overlap (e.g. during an animated route
     * transition), so this stack lets `attachStore`'s cleanup restore the previous root instead of
     * leaving a still-mounted root uncontrollable when a newer overlapping root detaches first.
     */
    __publicField(this, "attachedStores", []);
    /**
     * Store of the root that currently controls the handle: the most recently attached one still
     * mounted, or `null` when no root is attached. Imperative methods are no-ops while this is `null`.
     */
    __publicField(this, "attachedStoreValue", null);
    /**
     * Listeners notified when `attachedStore` changes, so detached triggers can follow the store pointer.
     */
    __publicField(this, "storeListeners", /* @__PURE__ */ new Set());
    this.fallbackStore = fallbackStore;
    this.componentName = componentName;
    this.throwOnMissingTrigger = throwOnMissingTrigger;
  }
  get attachedStore() {
    return this.attachedStoreValue;
  }
  /**
   * Store that detached triggers read from: the attached root's store, or an inert fallback store
   * used while no root is attached.
   * @internal
   */
  get store() {
    return this.attachedStoreValue ?? this.fallbackStore;
  }
  /**
   * Stable fallback store used for server rendering and hydration. Root stores cannot be recorded on
   * the handle during render because a handle can be shared by concurrent server-rendered requests.
   * @internal
   */
  get serverStore() {
    return this.fallbackStore;
  }
  /**
   * Subscribes to changes of the attached store pointer so detached triggers re-render and re-bind
   * when a root attaches or detaches. Returns a function that removes the listener.
   * @internal
   */
  subscribeStore(listener) {
    this.storeListeners.add(listener);
    return () => {
      this.storeListeners.delete(listener);
    };
  }
  /**
   * Points the handle at a root's store and notifies subscribers so detached triggers re-render and
   * re-register into it (their registration effect migrates them when the store pointer changes).
   * Returns a cleanup function that detaches the store again.
   * @internal
   */
  attachStore(newStore) {
    this.attachedStores.push(newStore);
    this.setActiveStore(newStore);
    if (true) {
      if (this.attachedStores.length > 1) {
        const dev = this;
        (dev.overlapWarningFrame ?? (dev.overlapWarningFrame = AnimationFrame.create())).request(() => {
          if (this.attachedStores.length > 1) {
            console.warn("Base UI: A handle is attached to more than one mounted root at the same time. The most recently mounted root takes over and the previous one stops being controlled by the handle. A handle should be used by a single root that stays mounted for the lifetime of the handle.");
          }
        });
      }
    }
    return () => {
      const index = this.attachedStores.lastIndexOf(newStore);
      if (index !== -1) {
        this.attachedStores.splice(index, 1);
      }
      this.setActiveStore(this.attachedStores[this.attachedStores.length - 1] ?? null);
    };
  }
  /**
   * Sets the store that currently controls the handle and notifies subscribers when it changes, so
   * detached triggers re-render and migrate their registration to the new store.
   */
  setActiveStore(store) {
    if (this.attachedStoreValue !== store) {
      this.attachedStoreValue = store;
      this.storeListeners.forEach((listener) => {
        listener();
      });
    }
  }
  /**
   * Opens the popup and associates it with the trigger with the given ID.
   * If the handle's `open()` accepts null, passing it opens the popup without an associated trigger.
   *
   * This method should only be called in an event handler or an effect (not during rendering).
   *
   * @param triggerId ID of the trigger to associate with the popup. The trigger must have this handle passed to its `handle` prop.
   */
  open(triggerId) {
    this.openByTrigger(triggerId);
  }
  /**
   * Closes the popup.
   *
   * This method should only be called in an event handler or an effect (not during rendering).
   */
  close() {
    this.closePopup();
  }
  /**
   * Whether the popup is currently open. Returns `false` while no root is attached to the handle.
   */
  get isOpen() {
    var _a2;
    return ((_a2 = this.attachedStore) == null ? void 0 : _a2.select("open")) ?? false;
  }
  /**
   * Implementation of `open()` and override point for subclasses.
   * Opens the attached root's store and associates it with the trigger with the given ID, or a
   * no-op (with a dev warning) while no root is attached.
   *
   * When a trigger ID is given but no matching trigger is registered, anchored popups throw (see
   * `throwOnMissingTrigger`); otherwise the popup opens unassociated with a dev warning.
   *
   * @param triggerId ID of the trigger to associate with the popup, or `null`/`undefined` to open
   * without associating any trigger.
   */
  openByTrigger(triggerId) {
    const attachedStore = this.attachedStore;
    if (attachedStore === null) {
      if (true) {
        console.warn(`Base UI: ${this.componentName}Handle.open() was called while no root using this handle is mounted. The call was ignored; mount a root with this handle before opening it imperatively.`);
      }
      return;
    }
    let triggerElement;
    if (triggerId) {
      for (let i = this.attachedStores.length - 1; i >= 0 && !triggerElement; i -= 1) {
        triggerElement = this.attachedStores[i].context.triggerElements.getById(triggerId);
      }
      triggerElement ?? (triggerElement = this.fallbackStore.context.triggerElements.getById(triggerId));
    }
    if (triggerId && !triggerElement) {
      if (this.throwOnMissingTrigger) {
        throw new Error(true ? formatErrorMessage_default(99, this.componentName, triggerId, this.componentName, '%sHandle.open() was called with the trigger id "%s", but no matching trigger is registered with this handle. An anchored popup cannot open without a trigger to anchor to. Pass the id of a mounted %s.Trigger that has this handle set on its "handle" prop.') : formatErrorMessage_default(99, this.componentName, triggerId, this.componentName));
      }
      if (true) {
        console.warn(`Base UI: ${this.componentName}Handle.open: No trigger found with id "${triggerId}". The popup will open, but the trigger will not be associated with it.`);
      }
    }
    attachedStore.setOpen(true, createChangeEventDetails(reason_parts_exports.imperativeAction, void 0, triggerElement));
  }
  /**
   * Implementation of `close()` and override point for subclasses.
   * Closes the attached root's store, or a no-op (with a dev warning) while no root is attached.
   */
  closePopup() {
    const attachedStore = this.attachedStore;
    if (attachedStore === null) {
      if (true) {
        console.warn(`Base UI: ${this.componentName}Handle.close() was called while no root using this handle is mounted. The call was ignored.`);
      }
      return;
    }
    attachedStore.setOpen(false, createChangeEventDetails(reason_parts_exports.imperativeAction));
  }
};

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/dialog/store/DialogHandle.mjs
var DialogHandle = class extends BasePopupHandle {
  constructor() {
    super(createNullDialogStore(), "Dialog", false);
  }
  /**
   * Opens the dialog with the given payload, without associating it with any trigger.
   *
   * This method should only be called in an event handler or an effect (not during rendering).
   *
   * @param payload Payload to set when opening the dialog. It is exposed to the root's render-prop children.
   */
  openWithPayload(payload) {
    const attachedStore = this.attachedStore;
    if (attachedStore === null) {
      if (true) {
        console.warn("Base UI: DialogHandle.openWithPayload() was called while no root using this handle is mounted. The call and its payload were ignored; mount a root with this handle before opening it imperatively.");
      }
      return;
    }
    attachedStore.set("payload", payload);
    attachedStore.setOpen(true, createChangeEventDetails(reason_parts_exports.imperativeAction));
  }
};
function createDialogHandle() {
  return new DialogHandle();
}

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/dialog/backdrop/DialogBackdropDataAttributes.mjs
var DialogBackdropDataAttributes_exports = {};
__export(DialogBackdropDataAttributes_exports, {
  closed: () => closed3,
  endingStyle: () => endingStyle4,
  open: () => open3,
  startingStyle: () => startingStyle4
});
var open3 = CommonPopupDataAttributes_exports.open;
var closed3 = CommonPopupDataAttributes_exports.closed;
var startingStyle4 = CommonPopupDataAttributes_exports.startingStyle;
var endingStyle4 = CommonPopupDataAttributes_exports.endingStyle;

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/dialog/close/DialogCloseDataAttributes.mjs
var DialogCloseDataAttributes_exports = {};
__export(DialogCloseDataAttributes_exports, {
  disabled: () => disabled2
});
var disabled2 = "data-disabled";

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/dialog/viewport/DialogViewportDataAttributes.mjs
var DialogViewportDataAttributes_exports = {};
__export(DialogViewportDataAttributes_exports, {
  closed: () => closed4,
  endingStyle: () => endingStyle5,
  nested: () => nested2,
  nestedDialogOpen: () => nestedDialogOpen2,
  open: () => open4,
  startingStyle: () => startingStyle5
});
var open4 = CommonPopupDataAttributes_exports.open;
var closed4 = CommonPopupDataAttributes_exports.closed;
var startingStyle5 = CommonPopupDataAttributes_exports.startingStyle;
var endingStyle5 = CommonPopupDataAttributes_exports.endingStyle;
var nested2 = "data-nested";
var nestedDialogOpen2 = "data-nested-dialog-open";

// node_modules/.pnpm/@base-ui+react@1.10.0_@types+react@19.3.4_react-dom@19.3.1_react@19.3.1__react@19.3.1/node_modules/@base-ui/react/dialog/trigger/DialogTriggerDataAttributes.mjs
var DialogTriggerDataAttributes_exports = {};
__export(DialogTriggerDataAttributes_exports, {
  disabled: () => disabled3,
  popupOpen: () => popupOpen3
});
var disabled3 = "data-disabled";
var popupOpen3 = CommonTriggerDataAttributes_exports.popupOpen;
export {
  index_parts_exports as Dialog,
  DialogBackdropDataAttributes_exports as DialogBackdropDataAttributes,
  DialogCloseDataAttributes_exports as DialogCloseDataAttributes,
  DialogPopupCssVars_exports as DialogPopupCssVariables,
  DialogPopupDataAttributes_exports as DialogPopupDataAttributes,
  DialogTriggerDataAttributes_exports as DialogTriggerDataAttributes,
  DialogViewportDataAttributes_exports as DialogViewportDataAttributes
};
/*! Bundled license information:

use-sync-external-store/cjs/use-sync-external-store-shim.development.js:
  (**
   * @license React
   * use-sync-external-store-shim.development.js
   *
   * Copyright (c) Meta Platforms, Inc. and affiliates.
   *
   * This source code is licensed under the MIT license found in the
   * LICENSE file in the root directory of this source tree.
   *)

use-sync-external-store/cjs/use-sync-external-store-shim/with-selector.development.js:
  (**
   * @license React
   * use-sync-external-store-shim/with-selector.development.js
   *
   * Copyright (c) Meta Platforms, Inc. and affiliates.
   *
   * This source code is licensed under the MIT license found in the
   * LICENSE file in the root directory of this source tree.
   *)
*/
//# sourceMappingURL=@base-ui_react_dialog.js.map
