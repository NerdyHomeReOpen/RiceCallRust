//! The shared classes of the App's `globals.css` (`@layer components`), in the same order and written with the same utilities.
//!
//! A selector is a class name, `name.modifier` for an element with both classes, or `ancestor name` for one inside another.
//! Hover and pressed states are variants of the utilities. Among rules for the same thing the more exact selector wins, then the later one.
//!
//! `frame-[picture,slice,width,outset]` is CSS's `border-image`: the edges of the picture keep their size and the middle is stretched.

pub static COMPONENTS: &[(&str, &str)] = &[
    // `@layer base`
    ("line", "text-text-color"),
    ("area", "text-text-color"),
    ("select", "text-text-color"),
    ("check", "w-[18px] min-w-[18px] h-[18px] shrink-0 cursor-pointer bg-[url('/ctrl/checkbox_icon.png')] hover:bg-x-[-18px] active:bg-x-[-36px]"),
    ("radio", "w-[18px] min-w-[18px] h-[18px] shrink-0 cursor-pointer bg-[url('/ctrl/radiobox_icon.png')] hover:bg-x-[-18px] active:bg-x-[-36px]"),
    ("disabled check", "bg-x-[-54px]!"),
    ("disabled radio", "bg-x-[-54px]!"),
    ("check.checked", "bg-y-[-18px]"),
    ("radio.checked", "bg-y-[-18px]"),
    ("disabled", "pointer-events-none! grayscale! text-text-color-senary!"),
    // `@layer components`
    ("resize-handle", "relative z-1 h-full cursor-ew-resize before:absolute before:inset-y-0 before:left-0 before:w-[5px]"),
    ("resize-handle-vertical", "relative w-full cursor-ns-resize before:absolute before:inset-x-0 before:-top-px before:h-[5px]"),
    ("tooltip", "px-[4px] py-[2px] leading-[calc(1em+3px)] text-text-tooltip border border-transparent frame-[ctrl/tooltips_bd.png,5_fill]"),
    ("input-box", "flex w-full"),
    ("input-box.row", "gap-0"),
    ("input-box.col", "gap-0"),
    ("input-box line", "relative w-full h-[23px] px-[4px] py-[2px]"),
    ("input-box area", "relative w-full h-[52px] px-[4px] py-[2px]"),
    ("field", "border border-transparent frame-[ctrl/edit_bg.png,5_fill] focus-within:frame-source-[ctrl/edit_focus_bg.png]"),
    ("search-box", "border border-transparent frame-[ctrl/edit_bg.png,5_fill] focus-within:frame-source-[ctrl/edit_focus_bg.png]"),
    ("disabled field", "text-text-field-disabled!"),
    ("field.read-only", "focus-within:frame-source-[ctrl/edit_bg.png]"),
    ("field.invalid", "outline-text-field-error"),
    ("permission-male", "w-[14px] min-w-[14px] h-[16px] min-h-[16px] mr-[2px] bg-no-repeat bg-auto bg-[url('/channel/UserIconsMale.png')]"),
    ("permission-female", "w-[14px] min-w-[14px] h-[16px] min-h-[16px] mr-[2px] bg-no-repeat bg-auto bg-[url('/channel/UserIconsFemale.png')]"),
    ("vip-icon", "min-w-[14px] min-h-[14px] mr-[2px] bg-no-repeat bg-auto bg-[url('/channel/vip_icons.png')]"),
    ("vip-icon-big", "min-w-[55px] min-h-[14px] mr-[2px] bg-no-repeat"),
    ("col", "flex! flex-col! gap-[5px] justify-start"),
    ("row", "flex! flex-row! gap-[5px] items-center"),
    ("popup-frame", "p-px bg-main-color after:absolute after:inset-0 after:z-20 after:pointer-events-none after:frame-[win_border.png,5_15]"),
    ("popup-frame.message-window", "after:frame-source-[im/win_border.png]"),
    ("window-frame", "fixed inset-0 z-10001 pointer-events-none frame-[win_border.png,5_15]"),
    ("popup-wrapper", "flex flex-1 flex-col min-h-0 overflow-hidden bg-popup-background"),
    ("popup-frame popup-wrapper", "rounded-b-[3px]"),
    ("popup-tabs", "flex h-[40px] frame-[ctrl/cells/tab-normal.png,3_fill]"),
    (
        "popup-tab",
        "flex items-center justify-center w-max min-w-[100px] h-full px-[10px] text-[12px] text-center cursor-pointer frame-[ctrl/cells/tab-normal.png,3_fill] \
         hover:frame-source-[ctrl/cells/tab-hover.png] active:frame-source-[ctrl/cells/tab-active.png]",
    ),
    ("popup-tab.selected", "frame-source-[ctrl/cells/tab-selected.png]"),
    ("popup-steps", "flex shrink-0 h-[40px] bg-popup-steps"),
    ("popup-step", "flex items-center justify-center px-[10px] text-text-popup-step whitespace-nowrap bg-popup-step"),
    (
        "main-tab",
        "relative flex shrink-0 items-center justify-center w-max min-w-[100px] h-[32px] px-[10px] text-[15px] text-secondary-color whitespace-nowrap cursor-pointer",
    ),
    ("main-tab.selected", "text-text-tab-selected frame-[ctrl/cells/main-tab-selected.png,0_8_fill,0_8]"),
    (
        "home-tab",
        "flex shrink-0 gap-[5px] items-center justify-center w-max min-w-[80px] h-[36px] text-[13px] text-text-toolbar whitespace-nowrap cursor-pointer hover:text-text-color-secondary",
    ),
    ("home-tab.selected", "frame-[ctrl/cells/home-tab-selected.png,0_0_2]"),
    ("friend-tab", "flex flex-1 items-center justify-center h-[36px] cursor-pointer frame-[ctrl/cells/friend-tab-normal.png,0_0_2_fill]"),
    ("friend-tab.selected", "frame-source-[ctrl/cells/friend-tab-selected.png]"),
    ("top-bar", "flex gap-[5px] w-full frame-[channel/channel_top_bg.png,5_5_1_fill]"),
    ("popup-body", "flex flex-1 min-h-0 frame-[dialog_body_bg.png,5_fill]"),
    ("popup-content", "flex flex-col w-full h-full px-[30px] py-[15px] overflow-x-hidden overflow-y-auto"),
    ("popup-footer", "flex shrink-0 gap-[10px] items-center justify-end h-[40px] px-[10px] bg-footer-background frame-[dialog_bottom_bg.png,1_5_5_fill]"),
    ("popup-footer.small", "pb-[2px]"),
    ("popup-footer.small button", "min-w-[76px] h-[24px]"),
    ("popup-footer.large button", "min-w-[70px] h-[26px]"),
    ("popup-footer.setting", "h-[38px]"),
    ("popup-footer.setting button", "min-w-[79px] h-[26px]"),
    (
        "select-box",
        "relative flex w-[100px] min-w-max max-w-full after:absolute after:top-[5px] after:right-0 after:z-1 after:w-[26px] after:h-[12px] after:pointer-events-none \
         after:bg-[url('/ctrl/combobox_triangle.png')] hover:after:bg-position-[-26px_0] active:after:bg-position-[-52px_0]",
    ),
    ("select-box select", "relative flex items-center w-full h-[23px] py-0 pr-[24px] pl-[4px]"),
    // A drop-down list that is only a line of text.
    (
        "select-box.plain",
        "w-auto min-w-0 after:top-[5px] after:w-[7px] after:h-[8px] after:bg-[url('/card/icon_arrow_down.png')] hover:after:bg-position-[0_0] active:after:bg-position-[0_0]",
    ),
    ("select-box.plain select", "h-[18px] pr-[14px] pl-0 text-text-color-secondary border-0 frame-none"),
    ("select-box.tall select", "h-[24px]!"),
    ("setting-tabs", "flex shrink-0 flex-col w-[160px] pt-[15px] frame-[setting_left_bg.png,5_1_130_5_fill]"),
    ("setting-tab", "flex shrink-0 items-center justify-center min-h-[30px] px-[10px] py-[7px] leading-[15px] text-center cursor-pointer"),
    ("setting-tab.selected", "bg-popup-background frame-[ctrl/cells/setting-tab-selected.png,1_0]"),
    ("setting-page", "flex flex-1 flex-col min-w-0 px-[20px] pt-[15px] overflow-x-hidden overflow-y-auto"),
    (
        "setting-title",
        "flex shrink-0 gap-[8px] items-center min-h-[22px] pl-[3px] leading-[15px] after:flex-1 after:min-w-[20px] after:h-px after:mb-px after:bg-setting-line",
    ),
    ("setting-group", "flex shrink-0 flex-col pt-[5px] pl-[10px]"),
    ("setting-row", "flex shrink-0 gap-[5px] items-center min-h-[22px] leading-[15px]"),
    ("setting-row.small", "min-h-[20px]"),
    ("setting-text", "py-[3px]"),
    ("setting-row.small setting-text", "py-0"),
    ("setting-row check", "ml-[5px]"),
    ("setting-row radio", "ml-[5px]"),
    ("setting-label", "flex shrink-0 items-center min-h-[22px] px-[3px] py-[3px] leading-[15px]"),
    ("setting-page field", "h-[22px] px-[5px]"),
    ("setting-page select", "h-[22px]"),
    ("setting-page button", "h-[23px]"),
    ("setting-list", "flex flex-1 flex-col min-h-0 overflow-auto bg-popup-page border border-setting-table-line"),
    ("setting-cell", "flex shrink-0 items-center h-[28px] leading-[15px] whitespace-nowrap border-r border-r-setting-table-line"),
    ("setting-cell.last", "border-r-0"),
    ("setting-head", "relative pr-[3px] pl-[7px] text-left bg-setting-table-header cursor-pointer hover:before:absolute hover:before:inset-0 hover:before:bg-hover"),
    ("setting-list resizer", "absolute top-0 right-0 w-[5px] h-full cursor-col-resize hover:bg-hover"),
    ("setting-data", "px-[3px] overflow-hidden border-b border-b-setting-table-line"),
    ("setting-list member", "flex gap-[7px] items-center min-w-0 pl-[3px] text-text-color-quaternary"),
    ("setting-list member.highlight", "text-text-nickname"),
    ("announcement-toolbar", "flex shrink-0 items-center pt-[7px] pb-[6px] pl-[9px] bg-popup-box-title"),
    ("announcement-toolbar tool-button", "w-[22px] h-[22px] px-0"),
    ("announcement-toolbar select", "h-[22px] pr-[18px] pl-[3px]"),
    ("dialog-content", "flex gap-[15px] items-center w-full h-fit min-h-[100px] px-[20px]"),
    ("dialog-form", "flex-1 min-w-0 overflow-x-hidden overflow-y-auto flex flex-col gap-[5px] px-[25px] pt-[20px]"),
    ("dialog-rows", "flex-1 min-w-0 overflow-x-hidden overflow-y-auto grid grid-cols-[minmax(62px,max-content)_minmax(0,210px)] gap-y-[5px] content-center-safe justify-center pt-[30px] px-[40px] pb-[20px]"),
    ("dialog-question", "flex items-center min-h-[36px] pr-[20px] pl-[65px]"),
    ("text-box", "px-[3px] py-[2px] border border-popup-box-border focus-within:frame-[ctrl/edit_focus_bg.png,5_fill]"),
    ("dialog-avatar", "shrink-0 w-[42px] h-[42px] border border-popup-box-border"),
    ("label", "block shrink-0 w-fit py-[4px] pr-[5px] leading-[15px]"),
    ("label.after-check", "shrink"),
    ("dialog-form label", "px-[3px] py-[2px] leading-[16px]"),
    ("dialog-rows label", "w-auto px-[3px] py-[3px] leading-[16px]"),
    ("dialog-question label", "py-[7px]"),
    ("dialog-form field", "shrink-0 w-full h-[26px] px-[5px]"),
    ("dialog-rows field", "w-full h-[22px] px-[5px]"),
    ("dialog-form area.field", "py-[3px]"),
    ("sub-text", "text-text-color-quaternary"),
    ("link-text", "text-text-link cursor-pointer hover:text-text-link-hover hover:underline"),
    ("error-text", "text-text-warning"),
    (
        "button",
        "flex shrink-0 items-center justify-center w-max min-w-[80px] h-[25px] px-[10px] text-text-color-secondary text-center cursor-pointer border border-transparent \
         frame-[ctrl/cells/button-normal.png,5_fill] hover:frame-source-[ctrl/cells/button-hover.png] active:frame-source-[ctrl/cells/button-active.png]",
    ),
    ("button.pressed", "frame-source-[ctrl/cells/button-active.png]"),
    (
        "button-primary",
        "text-text-inverse frame-source-[ctrl/cells/button-blue-normal.png] hover:frame-source-[ctrl/cells/button-blue-hover.png] \
         active:frame-source-[ctrl/cells/button-blue-active.png]",
    ),
    (
        "button-success",
        "text-text-inverse frame-source-[ctrl/cells/button-green-normal.png] hover:frame-source-[ctrl/cells/button-green-hover.png] \
         active:frame-source-[ctrl/cells/button-green-active.png]",
    ),
    (
        "button-silver",
        "frame-source-[ctrl/cells/button-silver-normal.png] hover:frame-source-[ctrl/cells/button-silver-hover.png] active:frame-source-[ctrl/cells/button-silver-active.png]",
    ),
    ("disabled button", "text-text-button-disabled! frame-source-[ctrl/cells/button-disabled.png]"),
    (
        "tool-button",
        "flex shrink-0 items-center justify-center gap-[5px] h-[26px] px-[4px] text-text-color-secondary cursor-pointer border border-transparent \
         hover:frame-[ctrl/cells/tool-button-hover.png,5_fill] active:frame-[ctrl/cells/tool-button-active.png,5_fill]",
    ),
    ("tool-button.pressed", "frame-[ctrl/cells/tool-button-active.png,5_fill]"),
    (
        "message-tool-button",
        "flex shrink-0 items-center justify-center w-[26px] h-[22px] whitespace-nowrap cursor-pointer \
         hover:frame-[ctrl/cells/message-tool-button-hover.png,5_fill] active:frame-[ctrl/cells/message-tool-button-active.png,5_fill]",
    ),
    ("message-tool-button.disabled", "opacity-50"),
    (
        "home-button",
        "flex shrink-0 gap-[5px] items-center justify-center w-max min-w-[81px] h-[24px] px-[7px] text-text-toolbar whitespace-nowrap cursor-pointer border border-transparent \
         hover:text-text-color-secondary hover:frame-[ctrl/cells/home-button-hover.png,5_fill] active:frame-[ctrl/cells/home-button-active.png,5_fill]",
    ),
    ("channel-item", "relative flex shrink-0 gap-[2px] items-center h-[25px] py-[2px] pr-[20px] mr-[5px] pl-[10px] hover:frame-[ctrl/cells/channel-item-hover.png,0_fill]"),
    ("friend-item", "hover:frame-[ctrl/cells/channel-item-hover.png,0_fill]"),
    ("channel-item.selected", "frame-[ctrl/cells/channel-item-selected.png,0_fill] hover:frame-[ctrl/cells/channel-item-selected.png,0_fill]"),
    ("friend-item.selected", "frame-[ctrl/cells/channel-item-selected.png,0_fill] hover:frame-[ctrl/cells/channel-item-selected.png,0_fill]"),
    (
        "friend-avatar",
        "relative shrink-0 w-[42px] h-[42px] p-px after:absolute after:inset-0 after:pointer-events-none after:bg-[url('/ctrl/cells/friend-avatar-online.png')]",
    ),
    ("friend-avatar.offline", "after:bg-[url('/ctrl/cells/friend-avatar-offline.png')]"),
    ("friend-avatar.offline avatar", "grayscale"),
    (
        "channel-tab",
        "relative flex items-center h-[32px] pt-[8px] pr-px -mt-[3px] text-text-channel-tab whitespace-nowrap cursor-pointer hover:text-text-channel-tab-hover",
    ),
    (
        "channel-tab.selected",
        "text-text-channel-tab-selected frame-[ctrl/cells/channel-tab-selected.png,5_4_0] after:absolute after:top-0 after:left-1/2 after:w-[70px] after:h-[10px] after:ml-[-35px] \
         after:pointer-events-none after:bg-[url('/channel/switch_arrow.png')] after:bg-position-[0_-10px]",
    ),
    ("channel-log", "leading-[calc(4/3)]"),
    ("event-tab", "relative min-w-[80px] h-[28px] px-[10px] pb-[16px] leading-[12px] text-center text-text-color-quinary cursor-pointer"),
    (
        "event-tab.selected",
        "text-text-color-secondary after:absolute after:bottom-0 after:left-1/2 after:w-[52px] after:h-[5px] after:-translate-x-1/2 after:bg-[url('/channel/chnEventtab.png')] \
         after:bg-position-[0_-5px]",
    ),
    ("event-list", "flex flex-1 flex-col min-h-0 overflow-y-auto bg-card-background"),
    ("event-row", "grid shrink-0 gap-x-[5px] items-center h-[29px] px-[18px] text-text-color-quaternary border-b border-b-event-line"),
    ("emoji-grid", "grid grid-cols-[repeat(10,28px)] auto-rows-[28px] w-[281px] h-[169px] overflow-y-auto border-t border-l border-border-subtle [&::-webkit-scrollbar]:hidden"),
    ("emoji-tab", "w-[42px] h-[32px] mt-[-1px] cursor-pointer hover:bg-x-[-42px]"),
    ("emoji-tab.selected", "bg-position-[0_-32px] hover:bg-position-[0_-32px]"),
    ("emoji-tab.unavailable", "pointer-events-none bg-position-[-126px_0]"),
    (
        "profile-tab",
        "flex flex-1 gap-[5px] items-center justify-center min-w-0 h-[38px] px-[5px] pb-[6px] text-text-inverse bg-center bg-no-repeat cursor-pointer \
         bg-[url('/ctrl/cells/profile-tab-normal.png')]",
    ),
    ("profile-tab.selected", "bg-[url('/ctrl/cells/profile-tab-selected.png')]"),
    (
        "profile-avatar",
        "relative shrink-0 w-[85px] h-[85px] p-[7px] after:absolute after:inset-0 after:pointer-events-none after:frame-[ctrl/cells/profile-avatar-normal.png,10]",
    ),
    ("profile-avatar.own", "hover:after:frame-source-[ctrl/cells/profile-avatar-hover.png]"),
    ("profile-buttons", "flex shrink-0 gap-[5px] justify-end h-[45px] pt-[6px] pr-[10px] bg-size-[100%_100%] bg-[url('/im/edit_area_bkrgd.png')]"),
    ("profile-footer", "flex shrink-0 gap-[3px] justify-end h-[39px] pt-[6px] pr-[6px] bg-footer-background border-t border-t-profile-line"),
    ("profile-buttons button", "h-[27px]"),
    ("profile-footer button", "h-[27px]"),
    ("profile-page", "flex flex-1 flex-col items-center min-h-0 pt-[3px] pr-px pb-[12px] overflow-x-hidden overflow-y-auto bg-card-background"),
    ("profile-section", "shrink-0 w-[405px] max-w-full"),
    ("profile-title", "mt-[14px] mb-[9px] leading-[18px] text-text-color-secondary"),
    (
        "profile-card",
        "flex gap-[7px] items-center min-w-0 h-[48px] p-[5px] text-text-color-quaternary cursor-pointer bg-profile-card border border-profile-card-border",
    ),
    ("profile-field", "flex flex-col min-w-0"),
    ("profile-field field", "w-full px-[5px] h-[25px]"),
    ("profile-field field.signature", "h-[23px]"),
    ("profile-field text-box", "w-full px-[5px]"),
    ("profile-field select", "h-[25px]"),
    (
        "profile-tip",
        "flex flex-col items-center justify-center w-full min-h-[76px] mt-[13px] mb-[4px] text-[16px] leading-[21px] text-text-server-tips text-center bg-no-repeat bg-center \
         bg-[url('/card/bg_list_tips.png')]",
    ),
    ("notice-menu", "fixed z-10000 flex flex-col w-[229px] pt-[4px] px-[2px] pb-px text-text-color-secondary bg-notice-menu rounded-[3px] outline-floating-border"),
    ("notice-title", "flex gap-[5px] items-center h-[26px] pr-[15px] pl-[10px] group-hover:bg-notice-menu-hover before:shrink-0 before:w-[16px] before:h-[16px]"),
    ("notice-title.friend", "before:bg-[url('/icon_notice_friend.png')]"),
    ("notice-title.system", "before:bg-[url('/icon_notice_system.png')]"),
    ("server-app", "flex flex-col items-center min-w-0 leading-[15px] text-center cursor-pointer"),
    ("server-app-icon", "shrink-0 w-[44px] h-[44px] mx-[6px] mb-[4px] bg-position-[-44px_0]"),
    ("server-app.wide server-app-icon", "mx-[11px]"),
    ("server-app.unavailable server-app-icon", "bg-position-[0_0]"),
    ("request-item", "group flex gap-[10px] pt-[8px] pr-[5px] pb-[10px] pl-[14px]"),
    ("request-options", "absolute right-[5px] bottom-[-2px] flex opacity-0 group-hover:opacity-100"),
    ("request-button", "relative flex items-center justify-center min-w-[40px] h-[28px] pb-px text-text-color-secondary whitespace-nowrap cursor-pointer"),
    (
        "request-button.left",
        "pr-[8px] pl-[13px] frame-[ctrl/cells/request-button-left-normal.png,7_fill] hover:frame-source-[ctrl/cells/request-button-left-hover.png] \
         active:frame-source-[ctrl/cells/request-button-left-active.png]",
    ),
    (
        "request-button.right",
        "pr-[12px] pl-[8px] frame-[ctrl/cells/request-button-right-normal.png,7_fill] hover:frame-source-[ctrl/cells/request-button-right-hover.png] \
         active:frame-source-[ctrl/cells/request-button-right-active.png] before:absolute before:top-[6px] before:left-[-1px] before:z-1 before:w-[2px] before:h-[16px] \
         before:bg-[url('/channel/icon_v_split.png')]",
    ),
    (
        "invite-search",
        "flex flex-1 items-center min-w-0 pr-[6px] pb-px pl-[6px] frame-[channel/channel_input.png,5_fill] focus-within:frame-source-[channel/channel_input_focus.png]",
    ),
    (
        "invite-button",
        "flex items-center justify-center shrink-0 min-w-[70px] h-[34px] px-[5px] pb-[6px] text-text-color-secondary cursor-pointer frame-[ctrl/cells/invite-button-normal.png,5_fill] \
         hover:frame-source-[ctrl/cells/invite-button-hover.png] active:frame-source-[ctrl/cells/invite-button-active.png]",
    ),
    ("disabled invite-button", "text-text-color-quinary!"),
    ("invite-row", "flex shrink-0 gap-[10px] items-center w-full h-[28px] px-[5px] mb-[2px] text-text-color-quaternary text-left cursor-pointer"),
    ("user-card-avatar", "frame-[im/im_photo_box.png,2_fill]"),
    (
        "message-box",
        "relative flex flex-1 items-start min-w-0 max-w-full pt-px pr-[5px] pb-px pl-[2px] frame-[channel/channel_input.png,5_fill] \
         focus-within:frame-source-[channel/channel_input_focus.png]",
    ),
    ("message-box.invalid", "bg-background border border-text-warning rounded-[5px] frame-none focus-within:frame-none"),
    (
        "mic-button",
        "flex flex-[0_1_208px] gap-[10px] items-center min-w-min h-[50px] pr-[13px] pl-[15px] cursor-pointer frame-[ctrl/cells/mic-button-normal.png,10_fill] \
         hover:frame-source-[ctrl/cells/mic-button-hover.png] active:frame-source-[ctrl/cells/mic-button-active.png]",
    ),
    (
        "mic-button.menu",
        "frame-source-[ctrl/cells/mic-button-menu-normal.png] hover:frame-source-[ctrl/cells/mic-button-menu-hover.png] active:frame-source-[ctrl/cells/mic-button-menu-active.png]",
    ),
    (
        "mic-button.queuing",
        "frame-source-[ctrl/cells/mic-button-queuing-normal.png] hover:frame-source-[ctrl/cells/mic-button-queuing-hover.png] \
         active:frame-source-[ctrl/cells/mic-button-queuing-active.png]",
    ),
    (
        "mic-button.speaking",
        "frame-source-[ctrl/cells/mic-button-speaking-normal.png] hover:frame-source-[ctrl/cells/mic-button-speaking-hover.png] \
         active:frame-source-[ctrl/cells/mic-button-speaking-active.png]",
    ),
    (
        "mic-menu-box",
        "w-[224px] pt-[9px] px-[9px] pb-[2px] before:absolute before:inset-0 before:-bottom-[13px] before:-z-1 before:pointer-events-none before:frame-[channel/mic_menu_bg.png,15_fill]",
    ),
    ("mic-menu-separator", "w-full min-h-px frame-[channel/spliter_SpecialMenu.png,0_45_fill]"),
    ("volume-box", "frame-[channel/volume_frame.png,10_fill]"),
    ("widget-bar", "frame-[channel/widgetbar_shadow.png,5_10_10,0_10_10,0_5_5]"),
    (
        "widget-bar-item",
        "flex gap-[5px] items-center justify-center min-w-[90px] h-[23px] pr-[10px] pl-[13px] text-[12px] text-text-toolbar whitespace-nowrap cursor-pointer \
         hover:text-text-color-secondary",
    ),
    ("widget-bar-item.selected", "text-text-color-secondary"),
    ("note-box", "frame-[channel/textblock_bkg.png,10_fill]"),
    ("mic-time", "frame-[channel/bkgrd_mic_time.png,3_fill]"),
    (
        "expand-button",
        "flex shrink-0 gap-[5px] items-center justify-center w-max min-w-[92px] h-[30px] px-[7px] text-text-color-secondary cursor-pointer bg-expand-button border border-expand-button-border",
    ),
    (
        "select",
        "border border-transparent frame-[ctrl/cells/combobox-normal.png,3_18_2_2_fill] hover:frame-source-[ctrl/cells/combobox-hover.png] \
         active:frame-source-[ctrl/cells/combobox-active.png]",
    ),
    (
        "color-box",
        "border border-transparent frame-[ctrl/cells/combobox-normal.png,3_18_2_2_fill] hover:frame-source-[ctrl/cells/combobox-hover.png] \
         active:frame-source-[ctrl/cells/combobox-active.png]",
    ),
    ("disabled select", "text-text-field-disabled! frame-source-[ctrl/cells/combobox-disabled.png]!"),
    ("disabled color-box", "text-text-field-disabled! frame-source-[ctrl/cells/combobox-disabled.png]!"),
    ("disabled select-box", "after:bg-position-[-78px_0]!"),
    ("dialog-form select", "h-[26px]"),
    ("dialog-form select-box", "after:top-[7px]"),
    ("profile-field select-box", "w-full min-w-0 after:top-[7px]"),
    (
        "account-box",
        "border border-transparent frame-[ctrl/cells/login-combobox-normal.png,5_30_3_5_fill] hover:frame-source-[ctrl/cells/login-combobox-hover.png] \
         focus-within:frame-source-[ctrl/cells/login-combobox-hover.png]",
    ),
    (
        "account-box-button",
        "flex items-center w-[26px] cursor-pointer before:relative before:top-[-1px] before:left-px before:w-full before:h-[12px] before:bg-[url('/login_combobox_triangle.png')] \
         group-hover:before:bg-position-[-26px_0] active:before:bg-position-[-52px_0]",
    ),
    ("auth-page", "flex flex-1 flex-col min-h-0 bg-background"),
    ("auth-scroll", "flex flex-1 flex-col min-h-0 overflow-y-auto"),
    ("auth-body", "flex flex-col items-center w-full h-full max-h-[373px] my-auto"),
    (
        "auth-footer",
        "flex shrink-0 items-center justify-between w-full h-[39px] pt-[2px] pr-[15px] pl-[16px] text-[12px] text-text-auth-link bg-auth-footer border-t border-t-auth-footer-line",
    ),
    ("auth-link", "flex gap-[5px] items-center cursor-pointer hover:text-text-auth-link-hover"),
    (
        "auth-button",
        "flex items-center justify-center shrink-0 w-[200px] h-[42px] text-[13px] text-text-inverse cursor-pointer border border-transparent \
         frame-[ctrl/cells/login-button-normal.png,7_fill] hover:frame-source-[ctrl/cells/login-button-hover.png] active:frame-source-[ctrl/cells/login-button-active.png]",
    ),
    ("floating", "frame-[ctrl/shadow.png,12,12,5]"),
    ("menu-box", "px-[1px] py-[3px] before:absolute before:inset-0 before:-z-1 before:frame-[ctrl/menu_bg.png,5_5_5_26_fill]"),
    ("menu-item", "text-text-menu hover:frame-[ctrl/cells/menu-item-hover.png,3_3_3_27_fill]"),
    ("disabled menu-item", "text-text-menu-disabled!"),
    ("menu-separator", "w-full min-h-px mt-[5px] mb-[4px] frame-[ctrl/menu_spliter.png,0_35_0_30_fill]"),
    ("search-box", "group flex items-center w-fit min-w-[150px] h-[30px]"),
    ("server-search-box", "relative flex gap-[2px] items-center w-max min-w-[180px] h-[25px] pt-[3px] pr-[8px] pb-[2px] pl-[8px] frame-[channel/channel_input.png,2_15_fill]"),
    ("search-icon", "min-w-[17px] min-h-[17px] m-[5px] bg-cover bg-[url('/channel/channel_search.png')] group-hover:bg-position-[-17px_0]"),
    ("search-input", "w-full h-full p-[5px] border-l border-l-border"),
    ("dialog-icon", "w-[36px] min-w-[36px] h-[36px] bg-no-repeat bg-contain"),
    ("dialog-message", "flex items-center justify-center"),
];
