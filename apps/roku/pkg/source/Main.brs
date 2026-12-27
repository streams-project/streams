sub Main(args as Dynamic)
    screen = CreateObject("roSGScreen")
    port = CreateObject("roMessagePort")
    screen.SetMessagePort(port)
    scene = screen.CreateScene("StreamsAppScene")
    channel = scene.FindNode("channel")
    if args <> invalid
        if type(args.server) = "String" or type(args.server) = "roString"
            channel.launchServer = args.server
        end if
    end if
    channel.launchReady = true
    channel.SetFocus(true)
    screen.Show()

    while true
        event = wait(0, port)
        if type(event) = "roSGScreenEvent"
            if event.IsScreenClosed() then return
        end if
    end while
end sub
