-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("addon-request")

local function close()
    window:close()
end

-- The key Enter does not answer: this has to be read.
window:on("click", "#allow", function()
    client.turn_addon(state.get("addon-request.id"), true)
    close()
end)

window:on("click", "#cancel", close)
window:on("cancel", "*", close)
