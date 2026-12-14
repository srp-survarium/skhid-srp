package survarium.controls
{
   import flash.display.DisplayObject;
   import flash.display.MovieClip;
   import flash.events.Event;
   import flash.events.MouseEvent;
   import flash.external.ExternalInterface;
   import flash.text.TextField;
   import flash.text.TextFormat;
   import flash.utils.Dictionary;
   import scaleform.clik.constants.InvalidationType;
   import scaleform.clik.controls.Button;
   import scaleform.clik.controls.ButtonBar;
   import scaleform.clik.controls.ScrollingList;
   import scaleform.clik.data.DataProvider;
   import scaleform.clik.events.ButtonEvent;
   import scaleform.gfx.MouseEventEx;
   import survarium.char.PlayerSkills;
   import survarium.data.LocalizationData;
   import survarium.face.FaceChoice;
   import survarium.animations.AnimationSetBox;
   import survarium.gsearch.MatchMakingSettings;
   import survarium.player.LocalPlayerProfile;
   import survarium.rooms.RoomsWindow;
   
   import survarium.item.ItemNames;
   import survarium.item.RerollPreview;

   public class PlayerRanking extends UIWindow
   {
      
      // the tabs: the top 100 (top100) and the league around the player (my_place)
      private static const TOP_TAB:int = 0;
      
      private static const MY_PLACE_TAB:int = 1;
      
      // the players a league shows, and the players before the player in "my place"
      private static const LEAGUE_SIZE:int = 100;
      
      private static const HALF_LEAGUE:int = 50;
      
      public var playerPlace:MovieClip;
      
      public var btnClanRank:Button;
      
      public var list:ScrollingList;
      
      public var tabBar:ButtonBar;
      
      public var txPlace:TextField;
      
      public var txRanking:TextField;
      
      public var txPlace2:TextField;
      
      public var txRanking2:TextField;
      
      public var txClan2:TextField;
      
      public var txNickname:TextField;
      
      public var txLabel:TextField;
      
      // The count of players (totalPlayers), in the second box.
      public var txPlayers:TextField;
      
      private var _thirdRight:Number;
      
      private static const PLAYERS_TITLE:String = "st_srp_players_title";
      
      private static const PLAYERS_FAVOURITE:String = "st_srp_players_favourite_weapon";
      
      protected var _player_data:Object;
      
      protected var _playersCache:Dictionary = new Dictionary();
      
      protected var _topLeague:Array = [];
      
      protected var _myLeague:Array = [];
      
      protected var _requestList:Array = new Array();
      
      protected var _additionalRequest:int = 5;
      
      protected var _minimumScrollUpdate:int = 3;
      
      protected var _lastScroll:int = 0;
      
      protected var _start_index:int = 0;
      
      protected var _request_index:int = 0;
      
      protected var _totalPlayers:uint = 0;
      
      // The right-click on a player is listened to (onActivate, once).
      private var _playerInfoClick:Boolean;
      
      protected const _total_renderers:int = 20;
      
      public function PlayerRanking()
      {
         super();
         // The third box's text ends where its stock label's field does (before a text: the field may size to it).
         this._thirdRight = this.txClan2.x + this.txClan2.width;
         // Its label as the second's (the clan ranking's was greyed): in its format, which the game's
         // Scaleform gives each new text (the language's), not only in the text it has now.
         var label:TextFormat = this.txClan2.defaultTextFormat;
         label.color = this.txRanking2.defaultTextFormat.color;
         this.txClan2.defaultTextFormat = label;
         this.txClan2.textColor = uint(label.color);
         // The Players page (the owner, 2026-12-08: no rating): the list's last column and the third box
         // over it are each player's favourite weapon (FavouriteWeapon); the second box, which had the
         // rating, the count of players; the clan ranking (never made) is gone.
         LocalizationData.addTextField(this.txPlace,"place");
         LocalizationData.addTextField(this.txNickname,"nickname");
         LocalizationData.addTextField(this.txRanking,PLAYERS_FAVOURITE);
         LocalizationData.addTextField(this.txLabel,PLAYERS_TITLE);
         LocalizationData.addTextField(this.txPlace2,"place");
         LocalizationData.addTextField(this.txRanking2,PLAYERS_TITLE);
         LocalizationData.addTextField(this.txClan2,PLAYERS_FAVOURITE);
         LocalizationData.addCallback(this.onLocal,PLAYERS_TITLE);
         this.btnClanRank.visible = false;
         this.playerPlace.background.gotoAndStop(1);
         // The second box's count ends as far before the next box's label as the place (the own place's
         // field) before the second's.
         var place:TextField = this.playerPlace.txPlace;
         var inset:Number = this.txRanking2.x - (this.playerPlace.x + place.x + place.width);
         this.txPlayers = new TextField();
         this.txPlayers.defaultTextFormat = place.defaultTextFormat;
         this.txPlayers.embedFonts = place.embedFonts;
         this.txPlayers.antiAliasType = place.antiAliasType;
         this.txPlayers.selectable = false;
         this.txPlayers.mouseEnabled = false;
         this.txPlayers.width = place.width;
         this.txPlayers.height = place.height;
         this.txPlayers.textColor = place.textColor;
         this.txPlayers.x = this.txClan2.x - inset - place.width;
         this.txPlayers.y = this.playerPlace.y + place.y;
         addChild(this.txPlayers);
         this.placeOwn();
      }
      
      public function set totalPlayers(value:int) : void
      {
         _totalPlayers = value;
         this.txPlayers.text = String(value);
         this._topLeague.length = Math.min(LEAGUE_SIZE,this._totalPlayers);
         var scrollIndex:int = this._start_index + this.list.scrollPosition;
         this.show_players_list(this._request_index,this._total_renderers,scrollIndex,false);
         invalidate(InvalidationType.SETTINGS);
      }
      
      public function set player_data(value:Object) : void
      {
         if(value)
         {
            value.is_local = true;
         }
         _player_data = value;
         this.playerPlace.data = this._player_data;
      }
      
      public function fillPlayers(players:Array) : void
      {
         // The items' and loadouts' names (item-names.md).
         if(ItemNames.take(players))
         {
            return;
         }
         // The answer to a mark of a move shown at once (lobby-prediction.md).
         if(LocalPlayerProfile.answerTake(players) || RerollPreview.take(players))
         {
            return;
         }
         // Another player's skills, before its kits (`93`, LobbyMenu.fill_victory_screen_player).
         if(PlayerSkills.take(players))
         {
            return;
         }
         // The rooms' answers come as ranking rows of their own range.
         if(RoomsWindow.take(players))
         {
            return;
         }
         if(NotificationListScrollContent.replayTake(players))
         {
            return;
         }
         if(MatchMakingSettings.pvbTake(players))
         {
            return;
         }
         // The kit presets' list (presets.md): the Character panel's.
         if(LocalPlayerProfile.presetsTake(players))
         {
            return;
         }
         // The shop's "Hide owned" box as the account last set it (shop-owned-mark.md).
         if(InventoryList.ownedTake(players))
         {
            return;
         }
         // The account's face (face-choice.md): srp's answer to the Face button's asks.
         if(FaceChoice.take(players))
         {
            return;
         }
         // The account's animation set (weapon-handling-021.md): the kit panel's box.
         if(AnimationSetBox.take(players))
         {
            return;
         }
         if(BottomPanel.matchesTake(players))
         {
            return;
         }
         trace("fillPlayers:: filled",players.length,"requested::",this._requestList.length);
         var i:uint = 0;
         var league:Array;
         var playerIndex:int;
         while(i < players.length)
         {
            playerIndex = this._requestList.shift();
            this._playersCache[playerIndex] = players[i];
            i++;
         }
         if(this.tabBar.selectedIndex == TOP_TAB)
         {
            league = this._topLeague;
         }
         else
         {
            league = this._myLeague;
         }
         i = 0;
         while(i < league.length)
         {
            if(!league[i])
            {
               league[i] = this._playersCache[this._start_index + i];
            }
            i++;
         }
         this.updateLocalPlayer(league);
         this.list.dataProvider = new DataProvider(league);
      }
      
      public function onActivate() : void
      {
         _playersCache = new Dictionary();
         var i:uint = 0;
         while(i < this._topLeague.length)
         {
            this._topLeague[i] = null;
            i++;
         }
         i = 0;
         while(i < this._myLeague.length)
         {
            this._myLeague[i] = null;
            i++;
         }
         this.request_players(0,LEAGUE_SIZE);
         if(this.tabBar.selectedIndex != TOP_TAB)
         {
            this.onIndexChange(null,true);
         }
         // A right-click on a row of either tab, any page, or on the
         // player's own place under them: "Show player's information".
         if(!this._playerInfoClick)
         {
            this._playerInfoClick = true;
            addEventListener(MouseEvent.CLICK,this.onPlayerRightClick);
         }
      }

      // The own favourite in the third box: after its label (as long as the language makes it), its number at
      // the box's end.
      private function placeOwn() : void
      {
         var left:Number = this.txClan2.x + 2 + (this.txClan2.text.length > 0 ? this.txClan2.textWidth + 8 : 0);
         this.playerPlace.placeOwn(left - this.playerPlace.x,this._thirdRight - 8 - this.playerPlace.x);
      }
      
      protected function onLocal(value:String) : void
      {
         this.placeOwn();
         this.tabBar.dataProvider = new DataProvider([{
            label:LocalizationData.getName("top100"),
            id:TOP_TAB
         },{
            label:LocalizationData.getName("my_place"),
            id:MY_PLACE_TAB
         }]);
         this.tabBar.addEventListener(ButtonEvent.CLICK,this.onIndexChange);
         this.tabBar.selectedIndex = TOP_TAB;
      }
      
      protected function onListScroll(event:Event) : void
      {
         var scrolled:int = Math.max(-20,Math.min(this._lastScroll - this.list.scrollPosition,20));
         _request_index = this.list.scrollPosition;
         var offset:int = scrolled < 0 ? (this._total_renderers + scrolled + this._additionalRequest) : -this._additionalRequest;
         scrolled = Math.abs(scrolled);
         trace("onListScroll",offset,"scrolled::",scrolled,Math.abs(scrolled),this._minimumScrollUpdate);
         if(scrolled > this._minimumScrollUpdate)
         {
            _lastScroll = this.list.scrollPosition;
            this.request_players(Math.max(this._start_index + this._request_index + offset,this._start_index),scrolled);
         }
      }
      
      protected function request_players(start:int, count:int, padded:Boolean = false) : void
      {
         trace("request_players_init:: start:",start,"count:",count);
         count += padded ? this._additionalRequest * 2 : 0;
         trace("request_players_count::",start,count,"total_players:",this._totalPlayers,"league_start:",this._start_index);
         if(start + count > this._totalPlayers)
         {
            count = Math.max(0,this._totalPlayers - start);
         }
         if(start + count - this._start_index > LEAGUE_SIZE)
         {
            count = Math.max(0,LEAGUE_SIZE - (start - this._start_index));
         }
         if(count == 0)
         {
            return;
         }
         trace("request_players_st::",start,count);
         var firstMissing:int = -1;
         var endMissing:int = -1;
         var i:int = 0;
         while(i < count)
         {
            if(!this._playersCache[start + i])
            {
               if(firstMissing == -1)
               {
                  firstMissing = i;
               }
               endMissing = i + 1;
            }
            i++;
         }
         trace("request_players_end::",firstMissing,endMissing);
         start += firstMissing;
         count = endMissing - firstMissing;
         if(count <= 0)
         {
            return;
         }
         i = 0;
         while(i < count)
         {
            this._requestList.push(start + i);
            i++;
         }
         trace("request_players_values: ",start,count,"st:",this._start_index,this.list.scrollPosition,"requested::",this._requestList.length);
         ExternalInterface.call("request_players_range",start,count);
      }
      
      protected function onIndexChange(event:Event, reload:Boolean = false) : void
      {
         trace("PR::change_league");
         var leagueSize:uint = LEAGUE_SIZE;
         this.list.scrollBar.removeEventListener(Event.SCROLL,this.onListScroll);
         var scrollIndex:int = this._start_index + this.list.scrollPosition;
         var total:int;
         if(this.tabBar.selectedIndex == TOP_TAB)
         {
            this.list.scrollPosition = 0;
            _lastScroll = 0;
            _request_index = 0;
            _start_index = 0;
            this.fillLists(this._topLeague,this._start_index);
            this.updateLocalPlayer(this._topLeague);
            this.list.dataProvider = new DataProvider(this._topLeague);
         }
         else if(this.tabBar.selectedIndex == MY_PLACE_TAB)
         {
            total = (this._totalPlayers);
            if(this._player_data.place + HALF_LEAGUE > total)
            {
               _start_index = Math.max(0,total - leagueSize);
            }
            else
            {
               _start_index = Math.max(0,this._player_data.place - HALF_LEAGUE);
            }
            trace("init_my_league:: from:",this._start_index,"to:",this._start_index + leagueSize);
            this.list.scrollPosition = Math.max(0,this._player_data.place - this._start_index - this._total_renderers / 2);
            _lastScroll = this.list.scrollPosition;
            if(this._player_data.place + this._total_renderers / 2 > total)
            {
               _request_index = Math.max(0,total - this._total_renderers);
            }
            else
            {
               _request_index = Math.max(0,this._player_data.place - this._total_renderers / 2);
            }
            this._myLeague.length = Math.min(leagueSize,this._totalPlayers - this._start_index);
            this.fillLists(this._myLeague,this._start_index);
            this.updateLocalPlayer(this._myLeague);
            this.list.dataProvider = new DataProvider(this._myLeague);
            this.show_players_list(this._request_index,this._total_renderers,scrollIndex,reload);
            this.list.scrollBar.addEventListener(Event.SCROLL,this.onListScroll);
         }
      }
      
      protected function show_players_list(requestIndex:int, count:int, lastIndex:int, reload:Boolean) : void
      {
         var shift:int;
         if(reload)
         {
            shift = this._total_renderers;
         }
         else
         {
            shift = Math.max(-this._total_renderers,Math.min(lastIndex - requestIndex,this._total_renderers));
         }
         var offset:int = shift < 0 ? (count + shift) : 0;
         var start:int;
         trace("show_players_list",this._start_index,"begin::",requestIndex,lastIndex,shift,count,"||",lastIndex,requestIndex);
         if(shift != 0)
         {
            start = requestIndex + offset;
            start = Math.max(this._start_index,start - this._additionalRequest);
            this.request_players(start,Math.abs(shift),true);
         }
      }
      
      protected function fillLists(league:Array, startIndex:int = 0) : void
      {
         trace("fillLists",league.length);
         var i:int = 0;
         while(i < league.length)
         {
            league[i] = this._playersCache[startIndex + i];
            i++;
         }
      }
      
      protected function updateLocalPlayer(league:Array) : void
      {
         var i:uint;
         if(this._player_data && league)
         {
            i = 0;
            while(i < league.length)
            {
               if(league[i] && league[i].nickname == this._player_data.nickname)
               {
                  league[i] = this._player_data;
                  break;
               }
               i++;
            }
         }
      }
      
      private function onPlayerRightClick(e:MouseEvent) : void
      {
         var ex:MouseEventEx = e as MouseEventEx;
         if(ex == null || ex.buttonIdx != MouseEventEx.RIGHT_BUTTON)
         {
            return;
         }
         for(var at:DisplayObject = e.target as DisplayObject; at != null; at = at.parent)
         {
            var row:Object = this.rankingRow(at);
            if(row != null)
            {
               LobbyMenu.showPlayerInfoMenu(String(row.nickname),uint(row.place),LobbyMenu.PLAYER_INFO_BY_PLACE,this);
               return;
            }
         }
      }
      
      // A row's data (RankingItemRenderer's): its place and nickname.
      private function rankingRow(at:DisplayObject) : Object
      {
         try
         {
            var data:Object = Object(at).data;
            if(data != null && data.nickname != null && int(data.place) > 0)
            {
               return data;
            }
         }
         catch(e:Error)
         {
         }
         return null;
      }
   }
}

