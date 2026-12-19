--!strict

local GameUI = require("mimi_police_game_ui")

local ROW = "mimi_police_cameras"
local LABEL = "Speed cameras"
local PICTURE = "mimi_police/camera.png"
local NAME = "Speed camera"
local CHECK_EVERY = 3.0
local MAKE_PER_TICK = 8

type Camera = { x: number, y: number, z: number }

local wanted = { show = false, sprite = 0, cameras = {} :: { Camera } }
local changed = false

local RETRY_EVERY = 20

local PLAIN_STYLE = vise.joaat("blip_style_objective")
local PLAIN_COLOUR = 0x333FC632
local mark_at: Camera? = nil
local REPORT_EVERY = 30.0
local report_clock = 5.0
local remade = 0
local row: number? = nil
local row_retry = 0.0
local sprite_retry = 0.0
local style_retry = 0.0
local style_row: number? = nil
local style: number? = nil
local style_sprite: number? = nil
local custom_sprite: number? = nil
local blips: { [number]: number } = {}
local check_clock = 0.0
local said: { [string]: boolean } = {}

local function say(key: string, text: string)
    if not said[key] then
        said[key] = true
        pcall(vise.log, "mimi_police: " .. text)
    end
end

say("start", "script started")

local function caps(): any
    return GameUI.capabilities or {}
end

local function number3(t: any): Camera?
    if type(t) ~= "table" then
        return nil
    end
    local x, y, z = tonumber(t[1]), tonumber(t[2]), tonumber(t[3])
    if x == nil or y == nil or z == nil or x ~= x or y ~= y or z ~= z then
        return nil
    end
    return { x = x, y = y, z = z }
end

local function parse_text(text: string): any
    local p: any = { show = string.find(text, '"show":true', 1, true) ~= nil, cameras = {} }
    p.sprite = tonumber(string.match(text, '"sprite":(%d+)')) or 0
    for x, y, z in string.gmatch(text, "%[(%-?[%d%.]+),(%-?[%d%.]+),(%-?[%d%.]+)%]") do
        table.insert(p.cameras, { tonumber(x), tonumber(y), tonumber(z) })
    end
    return p
end

local function on_cameras(p: any)
    local shape = type(p)
    if shape == "string" then
        p = parse_text(p)
    elseif shape == "table" and type(p.payload) == "string" then
        p = parse_text(p.payload)
    elseif shape == "table" and type(p.payload) == "table" then
        p = p.payload
    end
    if type(p) ~= "table" then
        say("payload", "camera list arrived as " .. shape .. ", which it can't read")
        return
    end
    local list: { Camera } = {}
    if type(p.cameras) == "table" then
        for _, c in p.cameras do
            local cam = number3(c)
            if cam ~= nil then
                table.insert(list, cam)
            end
        end
    end
    say("first_list", string.format("camera list arrived (as %s): %d camera(s), show %s",
        shape, #list, tostring(p.show == true)))
    local show = p.show == true
    local sprite = tonumber(p.sprite) or 0
    local same = show == wanted.show and sprite == wanted.sprite and #list == #wanted.cameras
    if same then
        for i, c in list do
            local o = wanted.cameras[i]
            if math.abs(c.x - o.x) > 0.5 or math.abs(c.y - o.y) > 0.5 then
                same = false
                break
            end
        end
    end
    if not same then
        wanted = { show = show, sprite = sprite, cameras = list }
        changed = true
    end
end

local function on_mark(p: any)
    local shape = type(p)
    if shape == "table" and p.payload ~= nil then
        p = p.payload
    end
    local at: Camera? = nil
    if type(p) == "table" then
        at = number3(p.at)
    elseif type(p) == "string" then
        local x, y, z = string.match(p, "%[(%-?[%d%.]+),(%-?[%d%.]+),(%-?[%d%.]+)%]")
        at = number3({ tonumber(x), tonumber(y), tonumber(z) })
    end
    if at ~= nil then
        mark_at = at
    else
        pcall(vise.log, "mimi_police: a waypoint request arrived as " .. shape .. ", which it can't read")
    end
end
pcall(vise.events.on, "mimi_police:mark", on_mark)

local check_mark: { at: Camera, wait: number, tried_blip: boolean }? = nil

local function mark(dt: number)
    if mark_at ~= nil then
        local at = mark_at
        mark_at = nil
        local ok, set, why = pcall(GameUI.map.destination.set_coords, { x = at.x, y = at.y, z = at.z })
        pcall(vise.log, string.format("mimi_police: waypoint at %.0f, %.0f: %s", at.x, at.y,
            if ok and set then "asked" else "failed: " .. tostring(if ok then why else set)))
        check_mark = { at = at, wait = 1.0, tried_blip = false }
    end
    local c = check_mark
    if c == nil then
        return
    end
    c.wait -= dt
    if c.wait > 0 then
        return
    end
    local ok, active = pcall(GameUI.map.destination.is_active)
    if ok and active then
        pcall(vise.log, "mimi_police: the waypoint is on the map")
        check_mark = nil
        return
    end
    if c.tried_blip then
        pcall(vise.log, "mimi_police: the game did not take the waypoint or the route")
        check_mark = nil
        return
    end

    c.tried_blip, c.wait = true, 1.0
    for i, cam in wanted.cameras do
        local id = blips[i]
        if id ~= nil and math.abs(cam.x - c.at.x) < 2 and math.abs(cam.y - c.at.y) < 2 then
            local okb, setb, whyb = pcall(GameUI.map.destination.set_blip, id)
            pcall(vise.log, "mimi_police: no waypoint yet; route to the camera's blip: "
                .. (if okb and setb then "asked" else "failed: " .. tostring(if okb then whyb else setb)))
            return
        end
    end
    pcall(vise.log, "mimi_police: no waypoint, and the camera has no blip to route to")
    check_mark = nil
end

local ok_on, on_err = pcall(vise.events.on, "mimi_police:cameras", on_cameras)
if not ok_on then
    say("events", "could not listen for the camera list: " .. tostring(on_err))
end

local function remove_blips()
    for i, id in blips do
        pcall(GameUI.remove_blip, id)
        blips[i] = nil
    end
end

local function remove_style()
    if style ~= nil then
        pcall(GameUI.map.remove_style, ROW)
        style, style_sprite, style_row = nil, nil, nil
    end
end

local function remove_row()
    if row ~= nil then
        pcall(GameUI.map.remove_row, ROW)
        row = nil
    end
end

local function clear()
    remove_blips()
    remove_style()
    remove_row()
end

local function ensure_row()
    if row ~= nil or row_retry > 0 then
        return
    end
    local ok, id, err = pcall(GameUI.map.row, ROW, { label = LABEL, image = PICTURE })
    if not (ok and type(id) == "number") then
        say("row_image", "row with picture failed (" .. tostring(if ok then err else id) .. "), trying without")
        ok, id, err = pcall(GameUI.map.row, ROW, { label = LABEL })
    end
    if ok and type(id) == "number" then
        row = id
        say("row", "added the '" .. LABEL .. "' row to the map")
    else
        row_retry = RETRY_EVERY
        say("row_failed", "could not add the map row (trying again every "
            .. RETRY_EVERY .. " s): " .. tostring(if ok then err else id))
    end
end

local function picture_sprite(): number?
    if custom_sprite == nil and sprite_retry <= 0 then
        local ok, sprite, err = pcall(GameUI.map.sprite, ROW, { image = PICTURE, frame = "none" })
        if ok and type(sprite) == "number" then
            custom_sprite = sprite
            say("sprite_ok", "loaded the camera picture")
        else
            sprite_retry = RETRY_EVERY
            say("sprite", "could not load the camera picture: " .. tostring(if ok then err else sprite))
        end
    end
    return custom_sprite
end

local function ensure_style(): number?
    local sprite = if wanted.sprite ~= 0 then wanted.sprite else picture_sprite()
    if style ~= nil and style_sprite == sprite and style_row == row then
        return style
    end
    if style ~= nil then
        remove_blips()
        remove_style()
    end
    if style_retry > 0 then
        return nil
    end
    local opts: any = { sprite = sprite, size = 1.0 }
    if row ~= nil then
        opts.category = row
    end
    local ok, made, err = pcall(GameUI.map.style, ROW, opts)
    if ok and type(made) == "number" then
        style, style_sprite, style_row = made, sprite, row
        remove_blips()
        say("style_ok", "made the camera style" .. (if row ~= nil then " under the row" else ""))
    else
        style_retry = RETRY_EVERY
        say("style", "could not make the camera style, using plain blips: " .. tostring(if ok then err else made))
    end
    return style
end

local function blip_alive(id: number): boolean
    local ok, x, y, z = pcall(vise.native.call, "MAP::GET_BLIP_COORDS", "i32->v3", id)
    return not ok or x ~= 0 or y ~= 0 or z ~= 0
end

local function sync(dt: number)
    if not wanted.show then
        if row ~= nil or style ~= nil or next(blips) ~= nil then
            clear()
        end
        changed = false
        return
    end
    if changed then
        changed = false
        remove_blips()
    end
    row_retry -= dt
    sprite_retry -= dt
    style_retry -= dt
    ensure_row()
    local s = ensure_style()
    check_clock -= dt
    if check_clock <= 0 then
        check_clock = CHECK_EVERY
        for i, id in blips do
            if not blip_alive(id) then
                blips[i] = nil
                remade += 1
            end
        end
    end
    report_clock -= dt
    if report_clock <= 0 then
        report_clock = REPORT_EVERY
        local alive, where = 0, ""
        for i, id in blips do
            local ok, x, y = pcall(vise.native.call, "MAP::GET_BLIP_COORDS", "i32->v3", id)
            if ok and (x ~= 0 or y ~= 0) then
                alive += 1
                if where == "" then
                    where = string.format(" (blip %d at %.0f, %.0f)", id, x, y)
                end
            end
        end
        pcall(vise.log, string.format("mimi_police: %d camera(s) wanted, %d blip(s) on the map%s, %d remade since start",
            #wanted.cameras, alive, where, remade))
    end
    local made = 0
    for i, c in wanted.cameras do
        if made >= MAKE_PER_TICK then
            break
        end
        if blips[i] == nil then
            made += 1
            local ok, id, err
            if s ~= nil then
                local opts: any = { coords = { x = c.x, y = c.y, z = c.z }, style = s }
                if caps().text_keys then
                    opts.text = NAME
                end
                ok, id, err = pcall(GameUI.blip, opts)
            else

                local opts: any = { coords = { x = c.x, y = c.y, z = c.z }, style = PLAIN_STYLE, text = NAME }
                if wanted.sprite ~= 0 then
                    opts.sprite = wanted.sprite
                end
                ok, id, err = pcall(GameUI.blip, opts)
                if not (ok and type(id) == "number") then
                    say("name", "could not name the camera blip (" .. tostring(if ok then err else id) .. "); unnamed")
                    opts.text = nil
                    ok, id, err = pcall(GameUI.blip, opts)
                end
                if ok and type(id) == "number" then
                    pcall(vise.native.call, "MAP::_BLIP_OVERRIDE_COLOUR", "i32,b,u32->b", id, true, PLAIN_COLOUR)
                end
            end
            if ok and type(id) == "number" then
                blips[i] = id
                say("blip_made", string.format("put a camera on the map at %.0f, %.0f (blip %d, %s)",
                    c.x, c.y, id, if s ~= nil then "camera style" else "objective style, named"))
            else
                say("blip", "could not add a camera blip: " .. tostring(if ok then err else id))
                break
            end
        end
    end
end

local first_tick = true

vise.on_tick(function(dt: number)
    pcall(GameUI.update)
    if first_tick then
        first_tick = false
        local c = caps()
        say("loaded", string.format("loaded; map rows %s, styles %s, pictures %s, blip names %s",
            tostring(c.map_rows), tostring(c.map_styles), tostring(c.map_sprites), tostring(c.text_keys)))
    end
    local ok, err = pcall(sync, dt)
    if not ok then
        say("tick", "map update failed: " .. tostring(err))
    end
    local okm, errm = pcall(mark, dt)
    if not okm then
        say("mark", "waypoint failed: " .. tostring(errm))
    end
end)

vise.on_unload(function(reason: string)
    if reason ~= "shutdown" then
        pcall(clear)
    end
end)
