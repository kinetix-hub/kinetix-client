-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local code = ui.window("code")

code:on("submit", "*", client.login)
code:on("click", "#ok", client.login)
code:on("cancel", "*", client.cancel)
code:on("click", "#cancel", client.cancel)
