package
{
   import flash.display.*;
   import flash.events.Event;
   import flash.events.MouseEvent;

   public dynamic class MenuCheck extends MovieClip
   {
      include "Capture.asinc"
      private var frame:int;

      public function MenuCheck()
      {
         addEventListener(Event.ENTER_FRAME,step);
      }

      private function bind(menu:Object, tab:int, labels:Array, selected:Array, choices:Object) : void
      {
         var settings:Array = [];
         var values:Array = [];
         for(var i:int = 0; i < labels.length; ++i)
         {
            settings.push({label:labels[i],setter:function(value:*):* { return value; },dataProvider:choices[i]});
            values.push({id:i,value:selected[i]});
         }
         menu.set_settings(tab,settings);
         menu.set_values(tab,values);
      }

      // The selected 0.21 face has a single backing frame. The other
      // tabs each have four bevel variants, including the previous tab.
      private function checkTabs(options:Object, active:int) : void
      {
         for(var i:int = 0; i < 4; ++i)
         {
            var tab:Object = options.tabs.getButtonAt(i);
            if(!tab || !tab.back || tab.selected != (i == active) || tab.back.totalFrames != (i == active ? 1 : 4))
            {
               trace("HOME RESULT fail wrong tab face",i,"for page",active);
               throw new Error("Wrong tab face at " + i + " when page " + active + " is selected");
            }
         }
      }

      private function pressTab(options:Object, index:int) : void
      {
         var tab:Object = options.tabs.getButtonAt(index);
         tab.dispatchEvent(new MouseEvent(MouseEvent.MOUSE_DOWN,true,false,72,13));
         tab.dispatchEvent(new MouseEvent(MouseEvent.MOUSE_UP,true,false,72,13));
         tab.dispatchEvent(new MouseEvent(MouseEvent.CLICK,true,false,72,13));
         if(options.tabs.selectedIndex != index || options.settings_content.currentFrame != index + 1)
            throw new Error("Clicked tab did not open its page " + index);
      }

      private function step(e:Event) : void
      {
         var menu:Object = root;
         var options:Object = menu.settings_window;
         var actions:Object = menu.action_select;
         ++frame;
         if(frame == 5)
         {
            stage.frameRate = 18;
            stage.align = StageAlign.TOP_LEFT;
            stage.scaleMode = StageScaleMode.NO_SCALE;
            menu.set_options([{label:"Back",action:"close"},{label:"Options",action:"settings"},
                              {label:"Leave match",action:"leave_match"},{label:"Quit to Windows",action:"exit_to_os"}]);
            stage.dispatchEvent(new Event(Event.RESIZE));
         }
         if(frame == 14)
         {
            if(!actions.btn_close || !actions.menu_buttons.getButtonAt(2)) throw new Error("Missing Esc buttons");
            capture("escape");
         }
         var messages:Object = loaderInfo.applicationDomain.getDefinition("survarium.controls.Message");
         if(frame == 17)
         {
            menu.set_labels([{name:"exit_match_confirm_text",label:"Are you sure you want to leave the match?"},
               {name:"exit_match_confirm_accept",label:"Quit"},{name:"exit_match_confirm_cancel",label:"Cancel"}]);
            var press:Class = loaderInfo.applicationDomain.getDefinition("scaleform.clik.events.ButtonBarEvent") as Class;
            actions.menu_buttons.dispatchEvent(new press(press.BUTTON_SELECT,false,true,2,actions.menu_buttons.getButtonAt(2)));
         }
         if(frame == 28)
         {
            if(messages.isAnyMessage() < 0) throw new Error("Missing leave match prompt");
            capture("leave");
         }
         if(frame == 29) messages.close(messages.isAnyMessage(),true);
         if(frame == 33)
         {
            menu.set_labels([{name:"gameplay_options_type",label:"Gameplay"},{name:"controllers_options_type",label:"Controls"},
               {name:"video_options_type",label:"Graphics"},{name:"sound_options_type",label:"Sound"},
               {name:"settings_label",label:"Settings"},{name:"button_apply",label:"Apply"},
               {name:"button_exit",label:"Exit"},{name:"button_cancel",label:"Cancel"},
               {name:"s_friends",label:"Friends"},{name:"s_cross",label:"Crosshair"},
               {name:"s_chat",label:"Chat"},{name:"s_minimap",label:"Minimap"},
               {name:"s_minimap_position",label:"Position"},{name:"s_quest_propgress",label:"Quest progress"},
               {name:"s_lobby",label:"Lobby"},{name:"s_chat_keys",label:"Chat"},{name:"s_game",label:"Game"},
               {name:"button_default_controls",label:"Default controls"},{name:"graphic",label:"Graphics"},
               {name:"button_default_video",label:"Defaults"},{name:"button_optimal_video",label:"Auto"},
               {name:"adjust_gamma",label:"Gamma"},{name:"s_sound_volume",label:"Volume"},
               {name:"s_voice_chat",label:"Voice chat"}]);
            var names:Array = ["Invitations from friends only","Notify when friends are online",
               "Enable message censorship","Accept private messages from friends only","Hide chat in match","Hide spam",
               "","Static crosshair","Fix minimap","","Show quest progress in match","Transparency"];
            var settings:Array = [];
            var values:Array = [];
            for(var i:int = 0; i < 16; ++i)
            {
               settings.push({label:names[i] || "",setter:function(value:*):* { return value; }});
               values.push({id:i,value:i == 7 || i >= 9 && i <= 11 ? 1 : 0});
            }
            settings[9].dataProvider = ["Off","Bottom","Top"];
            menu.set_settings(0,settings);
            menu.set_values(0,values);
            menu.srp_language("Language","Applies after restart.","english","english","english","English","ukrainian","Українська");
            menu.show_settings(true);
            menu.srp_slider_option("uro_fov","World FOV","65","50","100");
            menu.srp_weapon_view_texts("Weapon view","Applies after restart.");
            menu.srp_check_option("srp_weapon_fov_world","Use world field of view","0");
            menu.srp_slider_option("srp_weapon_fov","Default","65","40","100","1");
            menu.srp_slider_option("srp_weapon_fov_aimed","Aimed","325","200","650","10");
            menu.srp_slider_option("srp_weapon_fov_scope","Scoped","3250","1625","3250","100");
            menu.srp_slider_option("srp_sight_distance","Distance","0","-20","50","1");
         }
         if(frame == 45)
         {
            checkTabs(options,0);
            var content:Object = options.settings_content;
            var world:Object = content.getChildByName("_srp_fov");
            var view:Object = content.getChildByName("_srp_weapon_view");
            if(!world.visible || world.selectedIndex != 65 || !view.visible ||
               world.getBounds(content).bottom >= view.getBounds(content).top ||
               Math.abs(world.textField.y - world.textFieldValue.y) > 1)
               throw new Error("World FOV value, action or alignment");
            capture("options");
            if(!options.visible || actions.visible) throw new Error("Options tabs");
         }
         if(frame == 65)
         {
            var keys:Array = [];
            var groups:Array = [["Character","Inventory","Friends","Rooms","Ready"],["Chat","Team chat"],
               ["Forward","Back","Left","Right","Jump","Crouch","Sprint","Interact","Map"]];
            var bindings:Array = ["C","I","F","R","Enter","Enter","T","W","S","A","D","Space","Ctrl","Shift","E","M"];
            for(var group:int = 0; group < groups.length; ++group)
               for each(var action:String in groups[group])
                  keys.push({group_id:group,action_id:keys.length,type:1,label:action,key:bindings[keys.length]});
            menu.set_keybindings(keys);
            pressTab(options,1);
            bind(menu,1,["Invert mouse","Mouse sensitivity","Default controls"],[0,1.2,0],
               {1:{minimum:0.01,maximum:10,snapInterval:0.01}});
         }
         if(frame == 68)
         {
            menu.srp_check_option("srp_mouse_vertical_locked","Lock vertical sensitivity","1");
            menu.srp_slider_option("srp_mouse_vertical","Vertical sensitivity","100");
            menu.srp_slider_option("srp_hold_time","Key hold time, s","40","10","100","40");
            var hud:Array = ["HUD:"];
            while(hud.length < 15) hud.push("");
            menu.srp_hud_texts.apply(null,hud.concat(["Bindings","Movement","Combat","Items","Communication","Interface"]));
            menu.srp_keys("K\tw\t17\tW\nA\t7\tw\n");
         }
         if(frame == 74)
         {
            checkTabs(options,1);
            capture("controls");
         }
         if(frame == 76)
         {
            var click:Class = loaderInfo.applicationDomain.getDefinition("scaleform.clik.events.ButtonEvent") as Class;
            options.settings_content.getChildByName("_srp_keys_button").dispatchEvent(new click(click.CLICK));
         }
         if(frame == 84)
         {
            if(!options.getChildByName("_srp_keys_window").visible) throw new Error("Missing bindings");
            capture("bindings");
         }
         if(frame == 86) options.closePanel();
         if(frame == 87) messages.showMessage("enterKeyBind",{textLabel:"Press a key",textActionLabel:"Jump"});
         if(frame == 92)
         {
            if(messages.isAnyMessage() < 0) throw new Error("Missing key prompt");
            capture("key-prompt");
         }
         if(frame == 93) messages.close(messages.isAnyMessage(),true);
         if(frame == 94)
         {
            pressTab(options,2);
            var graphicsData:Object = {0:["Display 1"],1:["1920x1080","1280x720"],
               4:["Off","2x","4x"],5:["Bilinear","Trilinear","Anisotropic"],6:{minimum:0.5,maximum:1.5,snapInterval:0.01}};
            for(i = 8; i < 20; ++i) graphicsData[i] = ["Low","Medium","High"];
            bind(menu,2,["Monitor","Resolution","Fullscreen","Vertical sync","Antialiasing","Texture filtering",
               "Gamma","Field of view","Overall","Textures","Geometry","Shadows","Lighting","Water","Decorations",
               "Post process","Ambient occlusion","Particles","Motion blur","Distance detail"],
               [0,0,1,0,1,2,1,0,2,2,2,2,2,2,2,2,2,2,2,2],graphicsData);
         }
         if(frame == 100)
         {
            checkTabs(options,2);
            capture("graphics");
         }
         if(frame == 115)
         {
            pressTab(options,3);
            var volume:Object = {minimum:0,maximum:100,snapInterval:1};
            bind(menu,3,["Master","Game","Music","Voice","Microphone","Sensitivity","Push to talk"],
               [100,80,40,65,1,50,1],{0:volume,1:volume,2:volume,3:volume,5:volume});
         }
         if(frame == 125)
         {
            checkTabs(options,3);
            capture("sound");
         }
         if(frame == 140) pressTab(options,0);
         if(frame == 146)
         {
            checkTabs(options,0);
            menu.show_settings(false);
            if(!actions.visible) throw new Error("Esc menu did not return");
            trace("HOME RESULT pass");
            removeEventListener(Event.ENTER_FRAME,step);
         }
      }
   }
}
