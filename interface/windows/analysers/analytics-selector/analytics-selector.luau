-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local selector = ui.window("analytics-selector")

selector:on("click", "button", function(event)
    local button = event.item
    local window = ui.window(button.window)
    if button["is-open"] then
        window:close()
    else
        window:open()
    end
end)
