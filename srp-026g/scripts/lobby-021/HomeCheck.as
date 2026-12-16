package
{
   import flash.display.*;
   import flash.events.*;
   import flash.net.URLRequest;
   import flash.text.TextField;
   import flash.utils.getQualifiedClassName;
   import flash.system.*;
   import flash.geom.Rectangle;
   import flash.geom.Point;

   public dynamic class HomeCheck extends MovieClip
   {
      private var game:Object;
      private var domain:ApplicationDomain;
      include "Capture.asinc"
      include "ResultsCheck.asinc"
      private var frame:int;
      private var bar:Object;
      private var menu:Object;
      private var foot:Object;
      private var failures:Array = [];
      private var cards:Array = [];
      private var previewHeights:Array = [];
      private var actionBox:Rectangle;
      private var dialog:Object;
      private var scene:Object;

      public function HomeCheck()
      {
         addEventListener(Event.ADDED_TO_STAGE,init);
      }

      private function init(e:Event) : void
      {
         game = root;
         domain = loaderInfo.applicationDomain;
         stage.align = StageAlign.TOP_LEFT;
         stage.scaleMode = StageScaleMode.NO_SCALE;
         if(loaderInfo.parameters.scene)
         {
            var bg:Loader = new Loader();
            bg.contentLoaderInfo.addEventListener(Event.COMPLETE,function(e:Event):void { Bitmap(bg.content).smoothing = true; });
            bg.scaleX = bg.scaleY = 1.6;
            bg.x = -2112;
            bg.y = -72;
            addChild(bg); game.setChildIndex(this,0);
            bg.load(new URLRequest("stage.png"));
         }
         trace("HOME loaded",game,game.statusPanel,game.bottom_panel,game.topMenu);
         stage.frameRate = 18;
         addEventListener(Event.ENTER_FRAME,step);
      }

      private function check(ok:Boolean, why:String) : void
      {
         if(!ok) failures.push(why);
      }

      private function containsLabel(view:DisplayObject, text:String) : Boolean
      {
         if(!view.visible) return false;
         if(view is TextField) return TextField(view).text == text;
         var container:DisplayObjectContainer = view as DisplayObjectContainer;
         if(container)
            for(var i:int = 0; i < container.numChildren; i++)
               if(containsLabel(container.getChildAt(i),text)) return true;
         return false;
      }

      // Feed the same descriptors, kits and sellers as the normal list callbacks.
      // These small fixtures exercise both tile renderers without a game connection.
      private function equipmentData() : void
      {
         game.setup_player_profiles([{name:"Scout",level:8,state:0},{name:"Medic",level:6,state:0},
                                     {name:"Runner",level:4,state:0}]);
         game.select_player_profile(0);
         var list:Object = game.inventory_list;

         list.sellersTabPage.selectedIndex = 0;
         list.filterItems(null);
         list.checkbox_all_traders.selected = true;
         var items:Array = [], prices:Array = [], owned:Array = [];
         var names:Array = ["Vest","Cargo pants","Jacket","Gloves","Boots","Respirator","Trousers","Standard","Variant"];
         var categories:Array = [3,5,3,6,7,2,5,9,9];
         for(var i:int = 0; i < names.length; i++)
         {
            var id:int = 9001+i;
            items.push({dictId:id,name:names[i],category:categories[i],level:i+1,icon_row:i+1,icon_column:1,
                        is_stack:i >= 7,clip_size:i >= 7 ? 10 : 0,modifiers:[],item_properties:[]});
            prices.push({dictId:id,faction_id:0,level:0,cost:1200+i*500,condition_or_stack:10000});
            if(i < 4 || i >= 7)
               owned.push({id:i+1,dictId:id,faction_id:0,condition_or_stack:10000,modifiers:[],
                           rarity_level:0,reroll_time:0,is_attached_to:0,upgrades:[]});
         }
         items.push({dictId:9010,name:"Medkit",category:10,level:1,icon_row:1,icon_column:1,
                     is_stack:true,modifiers:[],item_properties:[]});
         owned.push({id:10,dictId:9010,faction_id:0,condition_or_stack:20,
                     rarity_level:0,modifiers:[],reroll_time:0,is_attached_to:0,upgrades:[]});
         game._itemDescriptor.setItemsDictionary(items);
         game.setup_shop_items(prices);
         var offers:Array = [];
         game.shop_list.forEachItem(function(value:*):Boolean { offers.push(value); return false; });
         list.setupShopItems(offers);
         list.setupBundleData([]);
         game.setup_inventory_data(owned);
         var body:Object = domain.getDefinition("survarium.data.Regeneration");
         body.delay.body = "5.5";
         body.speed.body = "0.0625";
         body.limit.body = "0.5";
         var mods:Array = [];
         for(i = 0; i < 68; ++i) mods.push(0);
         mods[2] = .12;
         mods[3] = .1;
         game.set_kit_modifiers.apply(game,mods);
         game.player_profile.enableSecondWeapon(false);
         skills("1:1:1",3,1);
         game.update_player_items_weight(18.5,30,-.1,.75,0,.03,0,30,0,0,0,-.02);
      }

      private function magazines() : void
      {
         var picker:Object = game.ammoShare;
         var rows:Array = [];
         for(var i:int = 0; i < 2; ++i)
         {
            var row:Object = game.inventory_list.getItemDataByDictId(9008+i).clone();
            row.weaponTarget = 1;
            row.slotId = 8+i;
            row.clipSize = 10;
            row.clipsInBag = 2;
            row.weight = .25;
            row.count = 10;
            row.value = 0;
            row.cost = 300;
            row.canBuy = false;
            rows.push(row);
         }
         picker.aviableWeight = 12;
         picker.ammoBags = 3;
         picker.activeIndex = 4;
         picker.setData(rows,[]);
         var btn:Object = game.player_profile.btnShowAmmo;
         var Click:Class = domain.getDefinition("scaleform.clik.events.ButtonEvent") as Class;
         btn.selected = true;
         btn.dispatchEvent(new Click("buttonClick"));
      }

      private function skills(choice:String, pockets:int, containers:int) : void
      {
         game.player_profile.fillProfileItems({profileId:1,items:[{itemId:1,slotId:2,condition_or_stack:10000},
            {itemId:2,slotId:4,condition_or_stack:10000},
            {itemId:10,slotId:13,condition_or_stack:2}],item_slots:pockets,artifact_slots:containers});
         var rows:Array = ["P2;L;0;0;1;0;-1","1;1;8","2;0;-1","3;0;-1","4;0;-1","5;0;-1",
                           "K;" + choice + ",2:0:0,3:0:0","Q;1:0,2:0,3:0"];
         var data:Array = [];
         for(var i:int = 0; i < rows.length; i++) data.push({place:2090000000+i,nickname:rows[i],rating:0,change:0});
         game.ranking_set_data(data);
      }

      private function find(view:DisplayObject, type:String) : Object
      {
         if(!view) return null;
         if(getQualifiedClassName(view) == type || view.name == type) return view;
         var container:DisplayObjectContainer = view as DisplayObjectContainer;
         if(container)
            for(var i:int = 0; i < container.numChildren; i++)
            {
               var child:Object = find(container.getChildAt(i),type);
               if(child) return child;
            }
         return null;
      }

      private function checkSlots(containers:int) : void
      {
         var count:int = 0;
         var doll:Object = game.player_profile.profileItems;
         for(var i:int = 13; i < 19; ++i)
         {
            var slot:Object = doll.getSlotAt(i);
            if(slot.visible && slot.artifact)
            {
               ++count;
               check(slot.currentFrame >= 121 && slot.currentFrame <= 160 &&
                     slot.textFieldLabel.defaultTextFormat.size == 12,"original artifact container");
            }
         }
         check(count == containers,"container count " + count);
         check(doll.getSlotAt(2).data.itemId == 1,"equipped vest");
         check(find(doll as DisplayObject,"SkillLockSpriteRed") != null,"blocked slot");
      }

      // Cards use the same property descriptors as the item detail checks.
      private function previews() : void
      {
         scene = domain.getDefinition("MainScene");
         var Props:Class = domain.getDefinition("survarium.data.PropertiesDescriptor") as Class;
         var props:Object = new Props("properties");
         var list:Array = [];
         for each(var spec:Array in [[1,"Damage"],[3,"Protection"],[15,"Weight"],[105,"Movement speed"],[6,"Armor"]])
            list.push({prop_id:spec[0],prop_name:spec[1],modifier_type:spec[0] == 105 ? 1 : 0,direction:1,postfix:spec[0] == 15 ? " kg" : "",comparable:true,min_value:0,max_value:100});
         for(var id:int = 138; id <= 162; ++id) list.push({prop_id:id,comparable:false});
         props.setPropertiesDictionary(list);
         domain.getDefinition("survarium.controls.ItemCompare").setPropsDescriptor(props);
         var Card:Class = domain.getDefinition("InventoryItemHint") as Class;
         var Data:Class = domain.getDefinition("survarium.data.ItemData") as Class;
         for(var i:int = 0; i < 2; ++i)
         {
            var item:Object = new Data();
            item.dictId = 9900 + i;
            item.name = i ? "Ranger" : "Frontier";
            item.descriptor = i ? 7 : domain.getDefinition("survarium.constants.ItemPlace").INVENTORY;
            item.isWeapon = true;
            item.category = 16;
            item.superCategory = 2;
            item.itemLevel = 8;
            item.modifiers = [];
            item.modifiersDefault = [];
            item.ammoText = "";
            item.properties = [{prop_id:1,prop_value:i ? "30" : "34"},{prop_id:15,prop_value:i ? "2" : "3"},
                               {prop_id:138,prop_value:"3"},{prop_id:139,prop_value:"30"},
                               {prop_id:140,prop_value:"70"},{prop_id:141,prop_value:".6"},
                               {prop_id:146,prop_value:"1"},{prop_id:147,prop_value:"2"}];
            var card:Object = new Card();
            game.addChild(card);
            card.x = game.player_profile.x + 588 + i * 260;
            card.y = game.player_profile.y + 48;
            card.data = item;
            cards.push(card);
         }
         cards[0].itemCompare.setSecondaryWeapon(cards[1].data);
         cards[1].itemCompare.setSecondaryWeapon(cards[0].data);
         cards[0].alignComparisonHeader(cards[1]);
      }

      private function standings() : void
      {
         game.shop_list.fillSellers([{faction_id:1,name:"Scavengers"},{faction_id:2,name:"Black Market"},
                                      {faction_id:3,name:"The Renaissance Army"},{faction_id:4,name:"The Fringe Settlers"}]);
         var levels:Array = [0,100,420,990,1840,3000];
         var names:Array = ["Recruit","Scout","Fighter","Veteran","Expert","Master"];
         var data:Array = [];
         for(var id:int = 1; id <= 4; id++)
            for(var i:int = 0; i < levels.length; i++)
               data.push({faction_id:id,level:i,reputation:levels[i],name:names[i]});
         game.setup_level_data(data);
         game.setup_player_progress(1,5,13347);
         game.setup_player_progress(2,5,3000);
         game.setup_player_progress(3,4,2999);
         game.setup_player_progress(4,5,65535);
         game.ranking_set_data([{place:2097700000,nickname:"FP1;4;69045"}]);
         game.shop_list.validateNow();
         game.set_quest_active_faction(1);
         game.set_active_faction(1,"Scavengers");
         check(game.questWindow.getFactionProgress(2).faction_rank == "I  Recruit","first point of prestige");
         check(game.questWindow.getFactionProgress(3).faction_rank == "Expert","no prestige before maximum");
         check(game.questWindow.getFactionProgress(4).faction_rank == "XXIII  Recruit","long reputation");
         check(game.questWindow.getFactionProgress(4).faction_current == 45,"carry after rollover");
      }

      private function step(e:Event) : void
      {
         try
         {
            ++frame;
            if(frame == 5)
            {
               bar = game.statusPanel;
               menu = game.topMenu;
               foot = game.bottom_panel;
               check(bar && menu && foot,"missing home");
               var labels:Object = {Play:"PLAY",player_level:"LEVEL",squad:"Squad",character:"Character",
                  inventory_label:"Inventory",shop:"Shop",missions:"Missions",clan:"Clan",
                  choose_faction_label:"Choose a faction",btn_show_log_list:"History",btn_friends:"Friends",
                  friend_state_lobby:"In lobby",friend_state_game:"In game",friend_state_offline:"Offline",
                  clan_control_tab:"Members",clan_options_tab:"Ranks",daily_message_label:"Message of the day",
                  clan_level_label:"Level",clan_players_list_availabe_prefix:"Members  ",clan_players_list_availabe_postfix:" ",
                  clan_players_rank_label:"Rank",clan_players_name_label:"Name",clan_players_status_label:"Status",
                  btn_rank_up_clan_memeber_label:"Promote",btn_rank_down_clan_memeber_label:"Demote",
                  btn_invite_clan_memeber_label:"Invite",btn_kick_clan_memeber_label:"Remove",btn_disband_clan_label:"Disband",
                  btn_add_rank_label:"Add rank",btn_remove_rank_label:"Remove rank",checkbox_clan_invite_permission:"Invite players",
                  checkbox_clan_member_kick_permission:"Remove members",checkbox_clan_change_rank_permission:"Manage ranks",
                  checkbox_clan_daily_message_permission:"Edit daily message",checkbox_battle_commander_permission:"Command in battle",
                  add:"Add",search_label:"Searching",search_range:"Level range",btnLeave:"Leave",
                  friend_invite:"Invitation",enter_search_player_name:"Search players",player_info_label:"Player details",
                  pd_weapon:"Weapon",filter_helmet:"Helmet",filter_mask:"Mask",filter_rig:"Rig",filter_body_armor:"Armor",
                  filter_gloves:"Gloves",filter_pants:"Pants",filter_boots:"Boots",show_ammo:"Show ammo",
                  filter_all:"All",filter_equipment:"Equipment",filter_weapons:"Weapons",filter_ammo:"Ammo",
                  filter_items:"Items",filter_upgrades:"Upgrades",btn_craft_label:"Upgrade",btn_reroll_label:"Modification",
                  home_map_1:"Radar",home_map_2:"School",home_map_3:"Chemical plant",clan_window_label:"Clan",clan_name:"Name",clan_abbreviation:"Tag",clan_name_default_text:"Clan name",
                  clan_abbreviation_default_text:"Tag",clan_abbreviation_info:"(3 to 6 characters)",clan_reserve_name_button_label:"Open an account",
                  clan_creation_info_label:"Create a clan",clan_creation_info_description:"Invite players to join your clan.",
                  clan_players_ready:"Ready ",clan_invite_player_button_label:"Invite",players_list_filter_text:"Find a player",
                  clan_registration_cost:"Registration\ncost",clan_buy_registration_button_label:"Pay",
                  clan_registration_paid:"Paid",clan_invite_accepted:"Accepted",clan_invite_pending:"Clan invite pending",
                  clan_leave_button_label:"Leave clan",clan_accept_button_label:"Register",clan_cancel_button_label:"Cancel",enter_chat_message:"Type a message",
                  clan_players_level_label:"Lvl",non_faction_items:"Any",ready:"Ready",not_ready:"Not ready",
                  pd_artifact:"Artifact",btn_upgrade_label:"Appearance",sell:"Sell",change:"Rename",ok:"OK",
                  scope_window_title:"Attachments",scope_screen_hint:"Choose an attachment.",
                  item_modification:"Item modification",cancel:"Cancel",reroll:"Clear",choose_modifier:"Choose a modifier",
                  points_aviable:"Points available",reward:"Reward",nickname:"Name",place:"Place",top100:"Players",my_place:"My place",
                  choose_faction_description:"Choose a faction to start earning reputation.",
                  faction_1_description:"The Scavengers explore abandoned settlements and trade what they find. Their camps welcome newcomers.",
                  quests_label:"Missions",shop_label:"Shop",faction_info:"Faction info",
                  confirm:"Confirm",item_hint_label:"Inventory",equipped:"Equipped",btn_reroll_change_label:"Reroll",camo_slot:"Camouflage",
                  modification_screen_hint:"Choose an item on the right to preview it.",
                  modification_screen_edit_decal_hint:"Select a decal to edit its position.",decal_slot:"Decal",
                  btn_item_craft:"Upgrade",item_craft_main_slot:"Item",item_craft_donor_slot:"Donor",
                  item_craft_label:"Upgrade equipment",new_modifier:"New modifier",
                  wear:"Equip",drop:"Drop",buy:"Buy",cost:"Cost",close:"Close",camouflage:"Camouflage",decals:"Decals"};
               for(var key:String in HarnessText.DATA.english) labels[key] = HarnessText.DATA.english[key];
               for(key in HarnessText.STOCK.english) labels[key] = HarnessText.STOCK.english[key];
               resultLabels(labels);
               game.set_localization_data(labels);
               game.set_squad_commander_mode(true);
               stage.dispatchEvent(new Event(Event.RESIZE));
            }
            if(frame == 9)
            {
               game.setPlayerInfo({generic_money:1254300,nickname:"Stalker_37"});
               game.set_player_level(37);
               bar.player_progress = 64;
               standings();
               game.set_players_online(412);
               game.set_games_online(37);
               game.set_play_button_state(0);
               domain.getDefinition("survarium.player.LocalPlayerProfile").presetsTake([{place:2090000000,nickname:"P2;L;0;1;1;0;0"}]);
               game.set_play_button_enabled(true);
               game.srp_faces(1,10);
               game.srp_lobby_state(2,2);
               foot.btnFriends.label = "3";
               foot.btnShowLogList.enabled = true;
               for each(var channel:String in ["General","Squad","Trade"])
               {
                  var i:int = ["General","Squad","Trade"].indexOf(channel);
                  foot.addTab({id:i,name:channel,channels:[i],closable:false,channel_to_send:i,save_history:true,tabs_group_id:0});
               }
            }
            if(frame == 23)
            {
               trace("HOME positions",bar.x,bar.y,bar.play_container.getBounds(this),bar.right_corner.getBounds(this),
                     foot.getBounds(this),foot.btnShowLogList.getBounds(this));
               trace("HOME equipment",game.inventory_list.label.getBounds(game.inventory_list),game.inventory_list.btnClose.getBounds(game.inventory_list),
                     menu.equipment,menu.equipment.getBounds(game.inventory_list));
               var center:Number = stage.stageWidth / (2 * game.scaleX);
               var play:Rectangle = bar.play_container.getBounds(this);
               check(Math.abs(play.left + play.width / 2 - center) < 3,"Play is centered");
               check(Math.abs(foot.x - bar.x) < 1,"footer uses same inset");
               check(bar.right_corner.getChildByName("bridge_top_panel") && bar.left_corner.getChildByName("bridge_top_panel"),"native top connectors");
               var faction:Object = bar.getChildByName("missions");
               check(faction.getChildByName("factionRank").text == "IV  VETERAN","rank title");
               check(!find(game as DisplayObject,"SrvQuestsPanel") && !containsLabel(faction as DisplayObject,"Missions"),"no mission overlay or caption");
               check(faction.getChildByName("factionPoints").text == "357 / 850","rank points");
               check(!foot.background.mask && !foot.background.mouseEnabled,"continuous click-through chat strip");
               check(!bar.right_corner.getChildByName("btn_premium") && !bar.right_corner.getChildByName("txPremium"),"no premium");
               check(menu.tabPage.dataProvider.length == 6,"six tabs");
               for(i=0;i<6;i++) trace("HOME tab",i,menu.getRenderer(i).textField.text,menu.getRenderer(i).getBounds(this));
               capture("ready");
            }
            if(frame == 44)
            {
               trace("HOME squad",game.squadList.getBounds(this),"funds",bar.silver,"play",bar.playBtn.textField2.text,bar.playBtn.label);
               check(game.squadList.y >= 99,"squad clears portrait");
               check(Math.abs(game.squadList.x - bar.x) <= 1,"squad follows inset");
               check(Math.abs(game.invitesContainer.x - game.squadList.x) < 1,"invites follow squad");
               check(bar.playBtn.textField2.text == "PLAY","Play uses client label");
               check(menu.tabPage.dataProvider[3].icon == 5,"Rooms uses original compass");
               check(bar.silver == 1254300,"silver reached equipment");
               game.set_squad_player(0,"Stalker_37",1,true);
               game.set_squad_player(1,"Scout",2,false);
            }
            if(frame == 50)
            {
               check(game.squadList.list.dataProvider.length == 2,"squad expands");
               check(game.invitesContainer.y > game.squadList.y + game.squadList.background.height,"invites clear members");
               var guest:TextField = game.squadList.list.getRendererAt(1).readyText;
               check(guest.numLines == 1 && guest.text == "Not ready" && guest.x + guest.width <= 79,"readable guest status");
               capture("squad-members");
            }
            if(frame == 60)
            {
               game.remove_squad_player(1);
               game.remove_squad_player(0);
            }
            if(frame == 67)
            {
               var listClick:Class = domain.getDefinition("scaleform.clik.events.ListEvent") as Class;
               game.squadList.list.dispatchEvent(new listClick(listClick.ITEM_CLICK,true,true,0,0,0,game.squadList.list.getRendererAt(0)));
            }
            if(frame == 70)
            {
               check(game.squadList.searchComponent.visible,"squad invite opens");
               capture("squad-invite");
            }
            if(frame == 76)
            {
               game.close_active_window();
               check(!game.squadList.searchComponent.visible,"squad invite closes");
               check(game.squadList.list.dataProvider.length == 1,"squad contracts");
               bar.getChildByName("portrait").dispatchEvent(new MouseEvent(MouseEvent.CLICK));
               check(domain.getDefinition("survarium.controls.Modals").any(),"portrait opens picker directly");
            }
            if(frame == 82) capture("portrait");
            if(frame == 93)
            {
               var maps:Array = domain.getDefinition("survarium.rooms.Maps").maps;
               if(!maps.length)
                  for each(var m:Array in [[1,1,0],[1,2,6],[1,3,7],[2,1,1],[2,2,8],[3,1,2]])
                     maps.push({level:m[0],weather:m[1],name:"home_map_"+m[0],loading:m[2]});
            }
            if(frame == 94)
               trace("HOME pool",domain.getDefinition("survarium.rooms.RoomsWindow").me,
                  domain.getDefinition("survarium.rooms.RoomsWindow").take([
                  {place:2060000010,nickname:"S1;M;6;0;2.4.6.10;4"},
                  {nickname:"0;1;1;1;4;0;1"},{nickname:"1;2;1;2;4;0;1"},{nickname:"2;3;1;3;4;0;0"},
                  {nickname:"3;4;2;1;2;0;1"},{nickname:"4;5;2;2;2;0;1"},{nickname:"5;6;3;1;3;0;0"}]));
            if(frame == 96)
            {
               var modals:Object = domain.getDefinition("survarium.controls.Modals");
               var popup:Object = modals.top();
               check(popup.getBounds(game).right <= stage.stageWidth / (2 * game.scaleX) - 140,"face stays clear");
               check(popup.getChildByName("face9") && popup.getChildByName("lobby3"),"both choices in one window");
               popup.getChildByName("face3").dispatchEvent(new MouseEvent(MouseEvent.CLICK));
               check(domain.getDefinition("survarium.face.FaceChoice").shared().shown == 3,"face picked");
               var row:Rectangle = popup.getChildByName("lobby3").getBounds(popup);
               popup.dispatchEvent(new MouseEvent(MouseEvent.MOUSE_DOWN,true,false,row.x+row.width/2,row.y+row.height/2));
               check(modals.top() == popup && popup.getChildByName("lobby3").alpha == 1 && popup.getChildByName("lobby1").alpha < 1,"lobby picked in same window");
               game.srp_lobby_state(1,3);
               check(popup.getChildByName("lobby0").alpha == 1,"squad guest keeps own scene");
               game.close_active_window();
               check(!modals.any(),"Esc dismisses combined picker");
               game.srp_faces(0,1);
               bar.getChildByName("portrait").dispatchEvent(new MouseEvent(MouseEvent.CLICK));
               check(modals.any() && !popup.getChildByName("face0") && popup.getChildByName("lobby3"),"one face leaves only scenes");
               game.close_active_window();
               game.srp_faces(1,10);
               menu.tabPage.selectedIndex = menu.BOTS_INDEX;
            }
            if(frame == 99) capture("bot-form");
            if(frame == 111)
            {
               var rooms:Object = domain.getDefinition("survarium.rooms.RoomsWindow").me;
               trace("HOME bots",rooms,rooms.shown,menu.getActiveWindow());
               check(rooms.shown && menu.getActiveWindow() == menu.MAP_INDEX,"Bots opens Rooms");
               check(containsLabel(rooms as DisplayObject,HarnessText.DATA.english.st_srp_rooms_pin_hint_bots),"With bots is selected");
               check(menu.tabPage.selectedIndex == menu.MAP_INDEX,"Rooms owns form");
               check(!find(rooms as DisplayObject,"1_3") && !find(rooms as DisplayObject,"3_1"),"Bots hides unavailable maps and weather");
               find(rooms as DisplayObject,"withBots").dispatchEvent(new MouseEvent(MouseEvent.CLICK));
               check(find(rooms as DisplayObject,"1_3") && find(rooms as DisplayObject,"3_1"),"Normal room restores maps and weather");
            }
            if(frame == 115) capture("create-room");
            if(frame == 120)
            {
               rooms = domain.getDefinition("survarium.rooms.RoomsWindow").me;
               var click:Class = domain.getDefinition("scaleform.clik.events.ButtonEvent") as Class;
               find(rooms as DisplayObject,"roomBack").dispatchEvent(new click(click.CLICK));
               check(!rooms.shown && menu.getActiveWindow() != menu.MAP_INDEX,"Bots Back closes");
               menu.tabPage.selectedIndex = menu.BOTS_INDEX;
               menu.tabPage.selectedIndex = menu.BOTS_INDEX;
               check(!rooms.shown && menu.getActiveWindow() != menu.MAP_INDEX,"second Bots press closes");
               menu.tabPage.selectedIndex = menu.BOTS_INDEX;
               find(rooms as DisplayObject,"roomClose").dispatchEvent(new click(click.CLICK));
               menu.tabPage.selectedIndex = menu.MAP_INDEX;
               check(rooms.shown && find(rooms as DisplayObject,"roomNew") && !find(rooms as DisplayObject,"roomBack"),"Rooms list after closing Bots with X");
               menu.toggleRoomsTab();
               menu.tabPage.selectedIndex = menu.BOTS_INDEX;
               game.close_active_window();
               menu.tabPage.selectedIndex = menu.MAP_INDEX;
               check(rooms.shown && find(rooms as DisplayObject,"roomNew") && !find(rooms as DisplayObject,"roomBack"),"Rooms list after closing Bots with Esc");
               find(rooms as DisplayObject,"roomNew").dispatchEvent(new click(click.CLICK));
               check(rooms.shown && find(rooms as DisplayObject,"roomBack"),"Rooms form");
               find(rooms as DisplayObject,"roomBack").dispatchEvent(new click(click.CLICK));
               check(rooms.shown && find(rooms as DisplayObject,"roomNew"),"Back to list");
               domain.getDefinition("survarium.rooms.RoomsWindow").take([
                  {place:2060000000,nickname:"S1;L;4;0"},
                  {nickname:"1001;0;15;8;0;0;0;0;0;Level 15;0;16"},
                  {nickname:"1002;0;10;8;0;0;0;0;0;Level 10;0;16"},
                  {nickname:"1003;0;6;8;0;0;0;0;0;Level 6;0;16"},
                  {nickname:"1004;0;15;8;0;0;0;0;0;FFA-only;0;16"}]);
            }
            if(frame == 122) capture("waiting");
            if(frame == 125)
            {
               domain.getDefinition("survarium.rooms.RoomsWindow").take([
                  {place:2060000000,nickname:"S1;L;4;0"},
                  {place:2060000001,nickname:"1001;15;0;10;20;2;754;1;0;Runner;0;0"},
                  {place:2060000002,nickname:"1002;15;15;10;3;3;12;2;0;Scout;0;17"},
                  {place:2060000003,nickname:"1003;10;0;10;5;0;0;0;1;Medic;0;15"},
                  {place:2060000004,nickname:"1004;14;15;8;11;2;905;4;0;Level 15;5;0"}]);
            }
            if(frame == 126)
            {
               var roomUi:Object = domain.getDefinition("survarium.rooms.RoomsWindow");
               find(roomUi.me as DisplayObject,"1001").dispatchEvent(new MouseEvent(MouseEvent.CLICK));
               var namesList:Array = [{place:2060301001,nickname:"S1;G;1001;20"}];
               for(var member:int = 0; member < 20; member++)
                  namesList.push({nickname:"P;" + member + ";15;0;0;1;0;0;0;" + (member+1) + ";0"},{nickname:"Runner_" + member});
               roomUi.take(namesList);
            }
            if(frame == 127) capture("rooms");
            if(frame == 128)
            {
               roomUi = domain.getDefinition("survarium.rooms.RoomsWindow");
               for(var pressRoom:int = 0; pressRoom < 2; pressRoom++)
                  find(roomUi.me as DisplayObject,"1002").dispatchEvent(new MouseEvent(MouseEvent.CLICK));
               roomUi.take([{place:2060401002,nickname:"S1;O;1002;3;1;15;9;15;0;0"}]);
            }
            if(frame == 129)
            {
               roomUi = domain.getDefinition("survarium.rooms.RoomsWindow");
               check(find(roomUi.me as DisplayObject,"roomOffer") != null,"loadout offer");
               capture("room-offer");
            }
            if(frame == 130)
            {
               roomUi = domain.getDefinition("survarium.rooms.RoomsWindow");
               var dismissOffer:Class = domain.getDefinition("scaleform.clik.events.ButtonEvent") as Class;
               find(roomUi.me as DisplayObject,"offerClose").dispatchEvent(new dismissOffer(dismissOffer.CLICK));
               find(domain.getDefinition("survarium.rooms.RoomsWindow").me as DisplayObject,"1003").dispatchEvent(new MouseEvent(MouseEvent.CLICK));
            }
            if(frame == 131) capture("room-pin");
            if(frame == 134)
            {
               domain.getDefinition("survarium.rooms.RoomsWindow").take([
                  {place:2060000001,nickname:"S1;R;1003;10;0;10;30;0;60;1;6;0;7;1;0;2;0;0"},{nickname:"A;010"},
                  {nickname:"P;0;8;1;1;0;0;0;Stalker_37"},{nickname:"P;1;9;0;0;0;0;0;Runner"},
                  {nickname:"P;2;7;0;0;0;0;0;Medic"},{nickname:"C;0;1;1;1;4"},{nickname:"C;1;4;1;0;2"},
                  {nickname:"C;2;6;1;0;3"},{nickname:"C;3;2;0;0;4"},
                  {nickname:"C;4;1;2;0;5"},{nickname:"C;5;4;0;0;6"},
                  {nickname:"C;6;3;1;0;9"},{nickname:"C;7;2;2;0;8"}]);
            }
            if(frame == 135) capture("inside");
            if(frame == 136)
            {
               rooms = domain.getDefinition("survarium.rooms.RoomsWindow").me;
               var myBounds:Rectangle = find(rooms as DisplayObject,"roomClose").getBounds(stage);
               find(rooms as DisplayObject,"allRooms").dispatchEvent(new MouseEvent(MouseEvent.CLICK));
               check(myBounds.equals(find(rooms as DisplayObject,"roomClose").getBounds(stage)), "room tabs keep their frame");
               capture("member-list");
            }
            if(frame == 137)
            {
               rooms = domain.getDefinition("survarium.rooms.RoomsWindow").me;
               find(rooms as DisplayObject,"myRoom").dispatchEvent(new MouseEvent(MouseEvent.CLICK));
               domain.getDefinition("survarium.rooms.RoomsWindow").take([{place:2060000001,nickname:"S1;N;0;0;0"}]);
               menu.toggleRoomsTab();
               check(!domain.getDefinition("survarium.rooms.RoomsWindow").me.shown,"Rooms closes");
               equipmentData();
               game.show_inventory_toggle();
            }
            if(frame == 141)
            {
               check(game.player_profile.getChildByName("regeneration").visible,"regen");
               check(game.player_profile.getChildByName("speed").visible,"speed");
               check(game.profileSelector.tabPage.container.getChildAt(0).btnChangeName.visible,"profile rename");
            }
            if(frame == 144)
            {
               check(game.inventory_list.visible && !game.inventory_list.isShop,"inventory");
               check(menu.equipment.getChildByName("owned").selected && !menu.equipment.getChildByName("shop").selected,
                     "only Inventory is pressed");
               check(menu.equipment.getChildByName("owned").x < menu.equipment.getChildByName("shop").x,
                     "Inventory before Shop");
               var list:Object = game.inventory_list;
               check(Math.abs(game.player_profile.y - list.y) < 1,"aligned equipment headers");
               check(list.inventoryTabPage.y >= menu.equipment.y + 46,"category icons clear tabs");
               check(game.profileSelector.y > game.player_profile.playerWeight.y + 40,"kits below stat strip");
               check(game.player_profile.profileItems.slotFoot.getBounds(game.player_profile).bottom <
                     game.player_profile.playerWeight.y,"boots clear stat strip");
               check(list.background.width == 580 && list.background.height == 902,"plate excludes shadow");
               check(list.itemsTileList.dataProvider.length == 5,"only five non-ammo tiles");
               check(list.inventoryTabPage.dataProvider.length == 5 && !containsLabel(list.inventoryTabPage as DisplayObject,"Ammo"),"five categories");
               check(list.inventoryTabPage.y < list.sellersTabPage.y && list.sellersTabPage.y < list.itemsTileList.y,"equipment row order");
               check(getQualifiedClassName(list.inventoryTabPage.container.getChildAt(0)) == "SrvCategoryTab","native category button");
               var firstKit:Object = game.profileSelector.tabPage.container.getChildAt(0);
               check(!firstKit.textFieldLevel.visible && firstKit.getChildByName("kitIcon").visible,"kit icon without extra level");
               check(!game.player_profile.checkbox_autorepair.visible,"no automatic repair");
               check(!list.itemControlPanel.getChildByName("btn_item_fix"),"no repair action");
               var pocket:Object = game.player_profile.profileItems.getSlotAt(13);
               var contents:Object = pocket.itemRenderer;
               check(contents.visible && !contents.textCount.visible && contents.slider.visible && contents.slider.value == 2,"stacked medkit uses only pips");
               check(contents.slider.getBounds(pocket).right <= 105 && contents.textCount.getBounds(pocket).right <= 105,
                     "pocket controls stay in the original slot");
               var emptyWeapon:Object = game.player_profile.profileItems.getSlotAt(0);
               var rightType:Class = domain.getDefinition("scaleform.gfx.MouseEventEx") as Class;
               var rightPress:Object = new rightType(MouseEvent.MOUSE_DOWN);
               rightPress.buttonIdx = 1;
               var beforePress:int = emptyWeapon.currentFrame;
               emptyWeapon.dispatchEvent(rightPress);
               check(emptyWeapon.currentFrame == beforePress,"right press leaves empty slot neutral");
               capture("inventory");
            }
            if(frame == 145)
            {
               // A compact fixture using the same membership, copy and bonus
               // tables the game supplies. No production set IDs are assumed.
               // The first reply can update rarity while the modifier list
               // still belongs to the previous rank. Reuse one tile throughout.
               var sample:Object = game.inventory_list.getItemDataByDictId(9001).clone();
               var tileClass:Class = domain.getDefinition("SrvItemRendererInv") as Class;
               var sampleTile:Object = new tileClass();
               var captionClass:Object = domain.getDefinition("survarium.controls.ItemCaption");
               for each(var rarity:int in [1,2,3,0])
               {
                  sample.rank = rarity;
                  captionClass.draw(sample,sampleTile.textName,sampleTile.sellerIcon,sampleTile.textLevel,sampleTile.modifierRank);
                  check(sampleTile.modifierRank.visible == (rarity > 0) &&
                        (!rarity || sampleTile.modifierRank.currentFrame == [1,2,3,5][rarity]),"upgrade stars " + rarity);
                  if(rarity == 3)
                     check(sampleTile.textName.textField.textColor == domain.getDefinition("survarium.constants.Colors").RANK_3,
                           "three modifiers use gold");
               }
               var membership:Object = domain.getDefinition("survarium.data.ArmourSets");
               for each(var part:int in [9001,9002,9004])
               {
                  membership.set[String(part)] = "review";
                  membership.slot[String(part)] = String(part == 9001 ? 2 : part == 9002 ? 4 : 5);
               }
               domain.getDefinition("survarium.data.Sets").pieces["review"] = "9001 9002 9004";
               domain.getDefinition("survarium.data.Sets").label["review"] = "st_srp_set_zubr_um4";
               var bonuses:Array = domain.getDefinition("survarium.data.SetBonusLines").rows;
               bonuses.push({set:"review",id:1124,icon:12,prop:106,value:"3",index:5,add:"3"});
               var propType:Class = domain.getDefinition("survarium.data.PropertiesDescriptor") as Class;
               var properties:Object = new propType("properties");
               properties.setPropertiesDictionary([{prop_id:106,prop_name:"Weight limit",modifier_type:0,postfix:" kg",direction:1,comparable:false}]);
               domain.getDefinition("survarium.controls.ItemCompare").setPropsDescriptor(properties);
               skills("1:1:1",3,1);
               game.update_player_items_weight(18.5,30,-.1,.75,0,.03,0,30,0,0,0,-.02);
            }
            if(frame == 146)
            {
               var mark:Object = game.player_profile.getChildByName("setBonus");
               check(mark.visible && containsLabel(mark as DisplayObject,"2 / 3"),"partial set visible");
               mark.dispatchEvent(new MouseEvent(MouseEvent.ROLL_OVER));
            }
            if(frame == 147)
            {
               var art:Object = find(game.player_profile as DisplayObject,"setPieces");
               check(art && art.numChildren == 3 && art.getChildByName("piece9001").getChildAt(0).alpha == 1 &&
                  art.getChildByName("piece9004").getChildAt(0).alpha < 1 &&
                  containsLabel(game.player_profile as DisplayObject,"+3 kg"),"dim missing gloves, preview bonus");
               capture("set-progress");
            }
            if(frame == 148)
            {
               game.player_profile.getChildByName("setBonus").dispatchEvent(new MouseEvent(MouseEvent.ROLL_OUT));
               var armourCard:Class = domain.getDefinition("InventoryItemHint") as Class;
               dialog = new armourCard();
               game.addChild(dialog);
               dialog.x = game.inventory_list.x - 267;
               dialog.y = game.inventory_list.y + 237;
               dialog.data = game.inventory_list.getItemDataByDictId(9004);
            }
            if(frame == 149)
            {
               var emblem:Object = dialog.getChildByName("setEmblem");
               check(emblem && emblem.visible && !containsLabel(dialog as DisplayObject,"2 / 3"),"compact set emblem");
               emblem.dispatchEvent(new MouseEvent(MouseEvent.ROLL_OVER));
               check(containsLabel(dialog as DisplayObject,"2 / 3") &&
                  find(dialog as DisplayObject,"piece9004").getChildAt(0).alpha < 1,"same equipment on item hover");
               capture("set-card");
            }
            if(frame == 150)
            {
               game.removeChild(dialog);
               game.player_profile.fillProfileItems({profileId:1,items:[{itemId:1,slotId:2,condition_or_stack:10000},
                  {itemId:2,slotId:4,condition_or_stack:10000},{itemId:4,slotId:5,condition_or_stack:10000}],
                  item_slots:3,artifact_slots:1});
               game.update_player_items_weight(18.5,33,-.1,.75,0,.03,0,30,0,0,0,-.02);
               mark = game.player_profile.getChildByName("setBonus");
               check(containsLabel(mark as DisplayObject,"3 / 3"),"full set active");
               mark.dispatchEvent(new MouseEvent(MouseEvent.ROLL_OVER));
            }
            if(frame == 151)
            {
               check(find(game.player_profile as DisplayObject,"piece9004").getChildAt(0).alpha == 1,"newly equipped gloves light up");
               capture("set-active");
            }
            if(frame == 152)
            {
               membership = domain.getDefinition("survarium.data.ArmourSets");
               for each(part in [9001,9002,9004]) delete membership.set[String(part)];
               domain.getDefinition("survarium.data.SetBonusLines").rows.pop();
               skills("1:1:1",3,1);
               game.update_player_items_weight(18.5,30,-.1,.75,0,.03,0,30,0,0,0,-.02);
               check(!game.player_profile.getChildByName("setBonus").visible,"no stale set on kit change");
            }
            if(frame == 153)
            {
               game.inventory_list.inventoryTabPage.selectedIndex = 2;
               game.inventory_list.sellersTabPage.selectedIndex = 2;
            }
            if(frame == 158)
            {
               var inventory:Object = game.inventory_list;
               for(var t:int = 0; t < 6; t++)
               {
                  var tab:Object = t ? inventory.sellersTabPage.getButtonAt(t-1) : inventory.checkbox_all_traders;
                  var box:Rectangle = tab.icon.getBounds(inventory);
                  var corner:Point = inventory.localToGlobal(new Point(11 + 95 * t,131));
                  check(Math.abs(box.x + box.width/2 - (53.5 + t*95)) < 2 &&
                     Math.abs(box.y + box.height/2 - 147) < 2,"centred seller " + t);
                  var far:Point = inventory.localToGlobal(new Point(96 + 95 * t,163));
                  var bounds:Rectangle = tab.getBounds(stage);
                  check(tab.mouseEnabled && !tab.mouseChildren && bounds.containsPoint(corner) &&
                     bounds.containsPoint(far),"seller hit area " + t);
                  // Ruffle's shape test uses the movie's unscaled coordinates.
                  // Check actual painted corners at 1:1, and stage bounds above
                  // at every scale including a 720 px viewport.
                  if(game.scaleX == 1)
                     check(tab.hitTestPoint(corner.x,corner.y,true) && tab.hitTestPoint(far.x,far.y,true),
                        "seller clickable beyond emblem " + t);
               }
               capture("filters");
            }
            if(frame == 159)
            {
               var sellers:Object = game.inventory_list.sellersTabPage;
               for each(var choice:int in [1,2,1,2,1,0,3,4,0,1,2])
               {
                  var seller:Object = sellers.getButtonAt(choice);
                  seller.dispatchEvent(new MouseEvent(MouseEvent.MOUSE_DOWN,true,false,15,12));
                  seller.dispatchEvent(new MouseEvent(MouseEvent.MOUSE_UP,true,false,15,12));
                  seller.dispatchEvent(new MouseEvent(MouseEvent.CLICK,true,false,15,12));
                  check(sellers.selectedIndex == choice && seller.selected && !game.inventory_list.checkbox_all_traders.selected,
                        "immediate seller switch " + choice);
               }
               var tabs:Object = game.inventory_list.optionControl;
               var actions:Class = domain.getDefinition("scaleform.clik.events.ButtonEvent") as Class;
               var types:Object = tabs.filterList;
               types.getRendererAt(0).dispatchEvent(new actions(actions.CLICK));
               check(types.getSelectedPositions().join(",") == "0" && !tabs.selectAll.selected,"subtype first click");
               types.getRendererAt(1).dispatchEvent(new actions(actions.CLICK));
               check(types.getSelectedPositions().join(",") == "1","subtype switch");
               var sceneType:Object = domain.getDefinition("MainScene");
               sceneType.isShift = true;
               types.getRendererAt(0).dispatchEvent(new actions(actions.CLICK));
               check(types.getSelectedPositions().join(",") == "0,1","subtype shift adds");
               types.getRendererAt(1).dispatchEvent(new actions(actions.CLICK));
               sceneType.isShift = false;
               check(types.getSelectedPositions().join(",") == "0","subtype shift removes");
               tabs.selectAll.dispatchEvent(new actions(actions.CLICK));
               check(!types.getSelectedPositions().length && tabs.selectAll.selected,"all clears subtypes");
            }
            if(frame == 169)
            {
               game.inventory_list.inventoryTabPage.selectedIndex = 0;
               game.inventory_list.sellersTabPage.selectedIndex = 0;
            }
            if(frame == 174)
            {
               var pencil:Class = domain.getDefinition("scaleform.clik.events.ButtonEvent") as Class;
               game.profileSelector.tabPage.container.getChildAt(1).btnChangeName.dispatchEvent(new pencil("buttonClick"));
            }
            if(frame == 177)
            {
               var editor:Object = domain.getDefinition("survarium.controls.Transient").top();
               check(editor && editor.name == "kitRename" && stage.focus == editor.getChildAt(0) &&
                     editor.getChildAt(0).text == "Medic","rename edits the chosen tab in place");
               capture("kit-rename");
            }
            if(frame == 184)
            {
               game.close_active_window();
               check(game.inventory_list.visible && !domain.getDefinition("survarium.controls.Transient").any(),
                     "Esc cancels just the edit");
            }
            if(frame == 185)
            {
               var transient:Object = domain.getDefinition("survarium.controls.Transient");
               var click:Class = domain.getDefinition("scaleform.clik.events.ButtonEvent") as Class;
               game.profileSelector.tabPage.container.getChildAt(2).btnChangeName.dispatchEvent(new click("buttonClick"));
               var field:TextField = transient.top().getChildAt(0) as TextField;
               field.text = "ab";
               field.dispatchEvent(new KeyboardEvent(KeyboardEvent.KEY_UP,true,false,0,13));
               check(transient.any(),"short kit name stays in edit");
               field.text = "Courier";
               field.dispatchEvent(new KeyboardEvent(KeyboardEvent.KEY_UP,true,false,0,13));
               check(!transient.any() && game.inventory_list.visible,"Enter saves kit in place");
               game.player_profile.dispatchEvent(new MouseEvent(MouseEvent.MOUSE_DOWN,true,false,40,15));
               var loadouts:Object = transient.top();
               if(!loadouts) throw new Error("loadout title missed the pointer");
            }
            if(frame == 186)
            {
               transient = domain.getDefinition("survarium.controls.Transient");
               loadouts = transient.top();
               capture("loadouts");
            }
            if(frame == 187)
            {
               transient = domain.getDefinition("survarium.controls.Transient");
               loadouts = transient.top();
               var preset:Object = loadouts.getChildByName("2");
               var edit:Rectangle = game.player_profile.presetRenameIcon(2).getBounds(preset);
               preset.dispatchEvent(new MouseEvent(MouseEvent.CLICK,true,false,edit.x+edit.width/2,edit.y+edit.height/2));
               check(transient.top().name == "kitRename","loadout edits inside its row");
               game.close_active_window();
               check(transient.top() == loadouts,"Esc returns to the loadout list");
               game.close_active_window();
            }
            if(frame == 187)
            {
               checkSlots(1);
               game.player_profile.enableSecondWeapon(true);
               skills("1:2:2",2,0);
            }
            if(frame == 193)
            {
               checkSlots(0);
               capture("perks");
            }
            if(frame == 215)
            {
               game.set_account_money({generic_money:0});
               magazines();
            }
            if(frame == 222)
            {
               var first:Object = game.ammoShare.getAmmoRenderer(0);
               check(first && !first.stepper_backpack.visible && !first.stepper_storage.visible &&
                  !first.textFieldEquipped.visible,"magazine icons only");
               trace("HOME before magazine edit");
               first.slider.choose(20);
               first.slider.choose(20);
            }
            if(frame == 232)
            {
               first = game.ammoShare.getAmmoRenderer(0);
               check(first.slider.value == 20 && first.get_required_price() == 0,"two magazines, no cost");
               var otherType:Object = game.ammoShare.getAmmoRenderer(1);
               check(otherType.slider.value == 10 && otherType.slider.total == 40,"capacity shared with separate type");
               check(!game.player_profile.ammoContainer.labelCostR.visible &&
                  game.player_profile.btnShowAmmo.selected && !game.player_profile.ammoContainer.btn_apply.enabled,
                  "click applies immediately at zero balance and drawer stays open");
               check(game.player_profile.ammoContainer.tx_total_label.text.indexOf("18.75") >= 0,"projected weight");
               var drawer:Object = game.player_profile.ammoContainer;
               check(first.y == otherType.y && !drawer.tx_total_label.visible &&
                  !drawer.btn_apply.visible && !drawer.btn_cancel.visible,"one row and no duplicate controls");
               capture("magazines");
            }
            if(frame == 257)
            {
               game.player_profile.ammoContainer.closePopup();
               check(!game.player_profile.btnShowAmmo.selected && !game.player_profile.ammoContainer.btn_apply.enabled,"no pending changes on close");
               game.set_account_money({generic_money:1254300});
            }
            if(frame == 270)
            {
               game.inventory_list.getItemRenderer(9003).dispatchEvent(new Event(domain.getDefinition("survarium.constants.Events").ITEM_RENAME,true));
            }
            if(frame == 276)
            {
               dialog = domain.getDefinition("survarium.controls.Transient").top();
               check(dialog && dialog.name == "itemRename" && dialog.getChildAt(0).text == "Jacket","equipment rename");
               capture("rename");
            }
            if(frame == 299)
            {
               game.close_active_window();
               previews();
            }
            if(frame == 305)
            {
               for each(var card:Object in cards)
               {
                  check(containsLabel(card as DisplayObject,"Ctrl") && containsLabel(card as DisplayObject,"Shift") && containsLabel(card as DisplayObject,"Alt"),"preview modifiers");
                  var keys:Object = find(card as DisplayObject,"previewKeys");
                  check(keys.getChildByName("Alt").alpha < 1,"idle key state");
                  previewHeights.push(card.height);
               }
               capture("comparison");
            }
            if(frame == 309) scene.isAlt = true;
            if(frame == 316)
            {
               for(i=0; i<cards.length; i++)
               {
                  check(cards[i].height == previewHeights[i],"Alt keeps card height " + i);
                  check(!containsLabel(cards[i] as DisplayObject,"With kit and skills"),"no duplicate Alt caption");
                  check(find(cards[i] as DisplayObject,"previewKeys").getChildByName("Alt").alpha == 1,"Alt active");
               }
               capture("alt");
            }
            if(frame == 328) scene.isCtrl = scene.isShift = scene.isAlt = true;
            if(frame == 334)
            {
               for each(card in cards)
                  for each(key in ["Ctrl","Shift","Alt"])
                     check(find(card as DisplayObject,"previewKeys").getChildByName(key).alpha == 1,"held " + key);
               capture("expanded");
            }
            if(frame == 357)
            {
               scene.isCtrl = scene.isShift = scene.isAlt = false;
               for each(card in cards) game.removeChild(card);
               game.item_control.setItemData(game.inventory_list.getItemDataByDictId(9003));
               game.inventory_list.dispatchEvent(new Event(domain.getDefinition("survarium.constants.Events").OPEN_MODIFIERS));
            }
            if(frame == 364)
            {
               check(game.modifierWindow.visible && !game.player_profile.visible,"appearance window");
               capture("appearance");
            }
            if(frame == 368)
            {
               var demo:Object = game.inventory_list.getItemDataByDictId(9003).clone();
               demo.category = domain.getDefinition("survarium.constants.ItemCategory").PISTOLS;
               demo.isWeapon = true;
               demo.camoAvailable = 1;
               var upgrade:Class = domain.getDefinition("survarium.upgrade.UpgradeWindow") as Class;
               upgrade.attachmentPairs[demo.dictId] = [domain.getDefinition("survarium.constants.ItemDictId").SHOP_SCOPE_FIRST];
               game.modifierWindow.setData(demo,true,upgrade.PAGE_ATTACHMENTS);
            }
            if(frame == 374)
            {
               var tray:Object = game.modifierWindow.container;
               actionBox = tray.btnCancel.getBounds(game);
               check(find(tray as DisplayObject,"survarium.upgrade::PageArrow").visible,"page arrows available");
               capture("attachments");
            }
            if(frame == 377)
            {
               click = domain.getDefinition("scaleform.clik.events.ButtonEvent") as Class;
               find(game.modifierWindow.container as DisplayObject,"survarium.upgrade::PageArrow").dispatchEvent(new click(click.CLICK));
            }
            if(frame == 382)
            {
               var switched:Rectangle = game.modifierWindow.container.btnCancel.getBounds(game);
               check(switched.equals(actionBox),"fixed page action");
               capture("appearance-page");
               delete domain.getDefinition("survarium.upgrade.UpgradeWindow").attachmentPairs[9003];
            }
            if(frame == 387)
            {
               click = domain.getDefinition("scaleform.clik.events.ButtonEvent") as Class;
               game.modifierWindow.container.dismiss.dispatchEvent(new click(click.CLICK));
               check(!game.modifierWindow.visible && !game.modifierWindow.infoContainer.visible,"appearance closes");
               domain.getDefinition("survarium.data.ItemRolls").kinds[9003] = "9001 9002";
               var roll:Object = domain.getDefinition("survarium.data.RollKinds");
               roll.prop[9001] = 105;
               roll.prop[9002] = 6;
               roll.icon[9001] = roll.icon[9002] = 0;
               roll.values[9001] = "0.01 0.02 0.03";
               roll.values[9002] = "2 3 5";
               var armour:Object = game.inventory_list.getItemDataByDictId(9003).clone();
               armour.itemId = 3;
               dialog = domain.getDefinition("survarium.controls.Message").showMessage("upgrade_item",armour,true);
            }
            if(frame == 394)
            {
               dialog.validateNow();
               dialog.updateModifiers({regular_cost:200,premium_cost:0,reroll_time:0,modifiers:[
                  {id:3001,icon:0,textValue:"Movement speed +3%",props:[{prop_id:105,prop_value:.03}],state:0},
                  {id:3002,icon:0,textValue:"Armor +5",props:[{prop_id:6,prop_value:5}],state:0}]});
            }
            if(frame == 401)
            {
               check(!dialog.checkBoxPremiumCost.visible,"silver only");
               capture("modifications");
            }
            if(frame == 422)
               domain.getDefinition("survarium.controls.Message").close(dialog.getMessageId(),true);
            if(frame == 427)
            {
               game.item_control.setItemData(game.inventory_list.getItemDataByDictId(9003));
               var costs:Array = [];
               costs[game.inventory_list.getItemDataByDictId(9003).itemLevel] = 1250;
               domain.getDefinition("survarium.messages.MessageCraftItem").setCraftRegularCost(costs);
               game.inventory_list.dispatchEvent(new Event(domain.getDefinition("survarium.constants.Events").CRAFFT_ITEM));
            }
            if(frame == 434)
            {
               dialog = find(game as DisplayObject,"SrvMessageCraftItemSkinned");
               check(dialog && dialog.dragItemSlot1.data.itemId == 3 && !dialog.checkBoxPremiumCost.visible,"upgrade target");
               capture("upgrade");
            }
            if(frame == 457)
               dialog.dispatchEvent(new Event("closeCraft"));
            if(frame == 465)
            {
               var ButtonEvent:Class = domain.getDefinition("scaleform.clik.events.ButtonEvent") as Class;
               menu.equipment.getChildByName("shop").dispatchEvent(new ButtonEvent("buttonClick"));
               check(game.inventory_list.visible && game.inventory_list.isShop,"Shop in same list");
            }
            if(frame == 471)
            {
               check(!menu.equipment.getChildByName("owned").selected && menu.equipment.getChildByName("shop").selected,
                     "only Shop is pressed");
               check(game.inventory_list.inventoryTabPage.dataProvider.length == 5,"five shop categories");
               check(game.inventory_list.itemsTileList.dataProvider.length == 7,"seven non-ammo shop offers");
               for(var cat:int = 0; cat < 5; ++cat)
               {
                  var categoryButton:Object = game.inventory_list.inventoryTabPage.getButtonAt(cat);
                  check(categoryButton.enabled && categoryButton.alpha == 1,"Shop restores category " + cat);
               }
               capture("shop");
            }
            if(frame == 484)
            {
               var buyIcon:Object = domain.getDefinition("survarium.data.IconContainer").getInstance("consumables").getIcon(0);
               domain.getDefinition("survarium.controls.Message").showMessage("ask",{
                  name:"Medkit",icon:buyIcon,price:6000,count:1,currentCount:0,is_stack:false,targetSlot:100},true);
            }
            if(frame == 488) capture("buy");
            if(frame == 503) game.close_active_window();
            if(frame == 516)
            {
               buyIcon = domain.getDefinition("survarium.data.IconContainer").getInstance("consumables").getIcon(0);
               dialog = domain.getDefinition("survarium.controls.Message").showMessage("ask",{
                  name:"Medkit",category:10,icon:buyIcon,price:100,count:5,currentCount:0,is_stack:true,targetSlot:100},true);
            }
            if(frame == 525)
            {
               dialog.slider.validateNow();
               check(dialog.slider.visible && dialog.slider.value == 30 && dialog.slider.textField.text == "30"
                     && dialog._CountPrice.textField.text.split(" ").join("") == "3000","initial quantity and total");
               capture("quantity");
            }
            if(frame == 543) dialog.slider.value = 5;
            if(frame == 545)
               check(dialog.slider.textField.text == "5" && dialog._CountPrice.textField.text.split(" ").join("") == "500",
                     "quantity change updates the amount displayed and the total");
            if(frame == 547) game.close_active_window();
            if(frame == 550)
               domain.getDefinition("survarium.controls.Message").showMessage("apply",{
                  text:"Items to sell: 3",silver:66250,label_ok:"Sell",onYes:function(data:Object):void {throw new Error("unintended sale");}},true);
            if(frame == 555) capture("sale");
            if(frame == 583) game.close_active_window();
            if(frame == 586)
            {
               menu.equipment.dispatchEvent(new MouseEvent(MouseEvent.MOUSE_DOWN,true,false,477,21));
               check(game.inventory_list.isShop,"silver is read only");
               menu.equipment.dispatchEvent(new MouseEvent(MouseEvent.MOUSE_DOWN,true,false,92,21));
               check(game.inventory_list.visible && !game.inventory_list.isShop,"back to Inventory");
               game.inventory_list.closeWindow();
               game.show_shop_toggle();
               check(game.inventory_list.visible && game.inventory_list.isShop,"Shop key from Home");
               game.inventory_list.closeWindow();
               check(menu.getActiveWindow() == -1,"Shop closes");
               game.questWindow.addQuest({quest_label:"Survival",text:"Finish three matches.",
                  quest_icon:0,dict_id:8,faction_id:1,proposal:false,useMultiplier:false,time_limit:5041,tasks:[],reward:[{type:2,amount:1017},{type:1,amount:170,param:1}]});
               game.questWindow.addQuest({quest_label:"Teamwork",text:"Win a match with your squad.",
                  quest_icon:1,dict_id:9,faction_id:1,proposal:false,useMultiplier:false,time_limit:2400,tasks:[],reward:[{type:2,amount:1017},{type:1,amount:170,param:1}]});
               bar.getChildByName("missions").dispatchEvent(new MouseEvent(MouseEvent.CLICK));
               check(game.questWindow.visible,"faction opens Missions");
            }
            if(frame == 591)
            {
               check(containsLabel(game.questWindow as DisplayObject,"IV  Veteran"),"prestige on faction tab");
               check(containsLabel(game.questWindow as DisplayObject,"Factions"),"faction title");
               check(containsLabel(game.questWindow as DisplayObject,"Survival"),"objective row");
               var rewards:Object = find(game.questWindow as DisplayObject,"rewardBar");
               check(rewards.visible && rewards.getButtonAt(0) && rewards.getButtonAt(1),"silver and reputation rewards");
               capture("factions");
            }
            if(frame == 607)
            {
               var factionClick:Class = domain.getDefinition("scaleform.clik.events.ButtonEvent") as Class;
               game.questWindow.getFactionButton(0).dispatchEvent(new factionClick(factionClick.CLICK,true));
               check(game.questWindow.factionDescription.visible,"active faction opens description");
               check(!game.questWindow.btnShop.parent && !game.questWindow.btnInfo.parent,"no shop or info shortcuts");
            }
            if(frame == 610) capture("history");
            if(frame == 627)
            {
               factionClick = domain.getDefinition("scaleform.clik.events.ButtonEvent") as Class;
               game.questWindow.getFactionButton(0).dispatchEvent(new factionClick(factionClick.CLICK,true));
               check(!game.questWindow.factionDescription.visible,"active faction returns to missions");
               game.set_quest_active_faction(0);
               game.questWindow.visible = true;
            }
            if(frame == 631) capture("chooser");
            if(frame == 652)
            {
               game.show_quests_toggle();
               check(!game.questWindow.visible,"missions closes");
               game.show_daily_reward_window();
               check(!game.has_active_message(),"daily stays off");
               var skills:Array = [];
               var ranks:Array = [];
               var names:Array = ["Endurance","Agility","First aid","Awareness","Mobility","Stamina","Breath","Grenadier",
                  "Athlete","Rapid","Packrat","Unstoppable","Second wind","Heavyweight","Sprint","Tracker",
                  "Runner","Scout","Medic","Veteran"];
               for(var k:int = 0; k < names.length; k++)
               {
                  skills.push({id:101+k,branch:0,max_value:3,name:names[k],description_1:"",description_2:["0","1","2","3"],
                     icon:k+1,column:(k%4)+1,row:int(k/4)+1,antiskills:[],branch_points:[0,3,7,12,17][int(k/4)]});
                  ranks.push({id:101+k,value:k < 2 ? 3 : 0});
               }
               game.charWindow.fillSkillsProperties(skills);
               game.charWindow.fillSkills(ranks);
               game.charWindow.setData({points_available:2});
               game.charWindow.fillSkillsProgress([{points:6},{points:0},{points:0},{points:0},{points:0}]);
               game.charWindow.skillsTabPage.selectedIndex = 0;
               menu.selectActiveWindow(menu.CHAR_INDEX);
               check(game.charWindow.visible,"Character");
            }
            if(frame == 657)
            {
               var cells:Object = find(game.charWindow as DisplayObject,"tierPoints");
               check(cells.numChildren == 17 && !cells.getChildByName("tier1point3") &&
                  cells.getChildByName("tier2point3") && !cells.getChildByName("tier5point0"),
                  "tier costs 3, 4, 5, 5 then no more points required");
               check(!game.charWindow.btn_set.visible && !game.charWindow.btn_cancel.visible &&
                  game.charWindow.btn_reroll.visible && game.charWindow.btn_reroll.y == 858,"only Clear in footer");
               check(game.charWindow.buildBar.getBounds(game.charWindow).top -
                  game.charWindow.btnClose.getBounds(game.charWindow).bottom >= 6,"Character close button gutter");
               capture("character");
            }
            if(frame == 665)
            {
               var tree:DisplayObjectContainer = find(game.charWindow as DisplayObject,"SrvSkillRendererCh").parent;
               var mouse:Class = domain.getDefinition("scaleform.gfx.MouseEventEx") as Class;
               for(var index:int = 0; index < tree.numChildren; index++)
               {
                  var skill:Object = tree.getChildAt(index);
                  if(skill.data.name == "First aid") break;
               }
               check(skill.data.name == "First aid" && skill.data.newValue == 0,"unspent skill");
               skill.dispatchEvent(new mouse(MouseEvent.CLICK));
               check(skill.data.newValue == 1 && !game.charWindow.btn_cancel.enabled,"click immediately saves point");
            }
            if(frame == 680)
            {
               menu.selectActiveWindow(menu.CLAN_INDEX);
               game.clanWindow.setState(0);
               game.clanWindow.createClanRenderer.clanPlayers = 0;
               check(game.clanWindow.visible && !game.charWindow.visible,"Clan");
            }
            if(frame == 685) capture("clan");
            if(frame == 705)
            {
               game.clanWindow.setState(1);
               var clanForm:Object = game.clanWindow.createClanRenderer;
               clanForm.setClanName("Black River","BRC");
               clanForm.setClanCreationCost(50000);
               clanForm.setClanCreationCostProgress(12000);
               clanForm.totalPlayers = 5;
               clanForm.clanPlayers = 2;
               clanForm.setPlayerData([{name:"Scout",id:1,status:0,cancelable:false},{name:"Medic",id:2,status:2,cancelable:true}]);
            }
            if(frame == 708) capture("founder");
            if(frame == 725) game.clanWindow.setState(2);
            if(frame == 728) capture("invited");
            if(frame == 747)
            {
               var players:Array = [{nickname:"Runner_02",place:1,rank:7,rating:1500,clan:""},
                                    {nickname:"Stalker_37",place:2,rank:6,rating:1400,clan:""},
                                    {nickname:"Scout_34",place:3,rank:4,rating:1200,clan:""}];
               game.ranking_set_player(players[1]);
               game.ranking_set_players_total_count(players.length);
               menu.selectActiveWindow(menu.RANK_INDEX);
               game.ranking_set_data(players);
               check(game.ranking.visible && !game.clanWindow.visible,"Players");
            }
            if(frame == 752) capture("players");
            if(frame == 775)
            {
               menu.selectActiveWindow(-1);
               menu.lockInventory(true);
               menu.selectActiveWindow(menu.SHOP_INDEX);
               check(!game.inventory_list.visible,"Shop respects lock");
               menu.lockInventory(false);
               bar.btn_settings.dispatchEvent(new MouseEvent(MouseEvent.CLICK));
            }
            if(frame == 781)
            {
               var chatType:Class = domain.getDefinition("SrvChatTab") as Class;
               dialog = new chatType();
               game.addChild(dialog);
               dialog.x = 112;
               dialog.y = 686;
               dialog.width = 540;
               dialog.height = 330;
               dialog.setData({id:1,name:"General chat",closable:false});
            }
            if(frame == 786) capture("chat");
            if(frame == 804)
            {
               game.removeChild(dialog);
               game.set_change_name_cost(0);
               var nameClick:Class = domain.getDefinition("scaleform.clik.events.ButtonEvent") as Class;
               bar.btnChangeName.dispatchEvent(new nameClick("buttonClick"));
               dialog = domain.getDefinition("survarium.controls.Transient").top();
               check(dialog && dialog.name == "nicknameRename","free nickname editor");
               capture("nickname");
            }
            if(frame == 825)
            {
               var editName:Object = dialog.getChildAt(0);
               editName.text = "Scout_34";
               editName.dispatchEvent(new Event(Event.CHANGE));
               editName.dispatchEvent(new KeyboardEvent(KeyboardEvent.KEY_UP,true,false,0,13));
               game.handle_nickname_validation(false,"Scout_34","Taken");
               check(dialog.parent && editName.text == "Scout_34","keep rejected name in place");
               editName.text = "Scout_35";
               editName.dispatchEvent(new Event(Event.CHANGE));
               editName.dispatchEvent(new KeyboardEvent(KeyboardEvent.KEY_UP,true,false,0,13));
               game.handle_nickname_validation(true,"Scout_35");
               check(!dialog.parent,"accepted nickname closes");
            }
            if(frame == 827)
            {
               game.set_friends_list([{name:"Runner_02",status:0,id:3},{name:"Scout_34",status:1,id:4},
                  {name:"Medic",status:2,id:5},{name:"Nomad",status:4,id:6,request:true}]);
               game.show_friends_toggle();
            }
            if(frame == 835) capture("friends");
            if(frame == 848)
            {
               game.show_friends_toggle();
               game.show_match_making(true);
               game.set_play_button_state(1);
               var queue:Array = [];
               for(var level:int = 0; level < 20; ++level) queue.push({level:level,value:1+(level*7)%12});
               game.set_mm_search_properties(queue);
               game.set_mm_search_range(1,6);
               game.set_mm_current_time(12);
            }
            if(frame == 855) capture("matchmaking");
            if(frame == 867)
            {
               game.show_match_making(false);
               game.set_play_button_state(0);
               game.show_player_info({nickname:"Scout_34",profiles:[{name:"Scout",level:8,state:0,items:[]}],skills:[]});
            }
            if(frame == 876) capture("player-info");
            if(frame == 885)
            {
               var showSkills:Object = find(game as DisplayObject,"btnSkills");
               check(showSkills && showSkills.label == "Character","read-only character button");
               click = domain.getDefinition("scaleform.clik.events.ButtonEvent") as Class;
               showSkills.dispatchEvent(new click(click.CLICK));
            }
            if(frame == 891) capture("player-character");
            if(frame == 904)
            {
               game.close_active_window();
               menu.selectActiveWindow(menu.CLAN_INDEX);
               game.clanWindow.setState(4);
               game.set_clan_name("Black River","BRC");
               game.set_clan_progress(100,500,315,2,3);
               game.clanWindow.manageClanRenderer.setDailyMessage("Welcome to Black River.");
               game.set_clan_ranks([{id:1,name:"Founder"},{id:2,name:"Member"}]);
               game.set_clan_players_list([{id:1,name:"Stalker_37",status:"In lobby",rank:"Founder",level:8},
                  {id:2,name:"Scout_34",status:"In game",rank:"Member",level:6}]);
               game.clanWindow.manageClanRenderer.mainTabBar.selectedIndex = 0;
            }
            if(frame == 913) capture("clan-members");
            if(frame == 921) game.clanWindow.manageClanRenderer.mainTabBar.selectedIndex = 1;
            if(frame == 930) capture("clan-ranks");
            if(frame >= 940) resultsCheck();
            if(frame == 1010)
            {
               removeEventListener(Event.ENTER_FRAME,step);
               trace("HOME RESULT",failures.length ? "fail " + failures.join(", ") : "pass");
            }
         }
         catch(problem:Error)
         {
            trace("HOME RESULT fail",frame,problem,problem.getStackTrace());
            removeEventListener(Event.ENTER_FRAME,step);
         }
      }
   }
}
