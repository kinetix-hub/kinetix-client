-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local bar = ui.window("status-bar")
local COMPACT = "layout.status-bar.compact"

bar:on("right-click", ".vitals", function()
    local is_compact = state.get(COMPACT)
    ui.menu({
        { id = "plain", tr = "status-bar.plain", checked = not is_compact },
        { id = "compact", tr = "status-bar.compact", checked = is_compact },
    }, function(id)
        state.set(COMPACT, id == "compact")
    end)
end)
