package survarium.messages
{
   import flash.display.DisplayObject;
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.geom.Rectangle;
   import flash.events.MouseEvent;
   import flash.text.TextField;
   import flash.text.TextFieldAutoSize;
   import flash.text.TextFormat;
   import flash.utils.getDefinitionByName;
   import flash.utils.getQualifiedClassName;
   import scaleform.clik.controls.Button;
   import scaleform.clik.events.ButtonEvent;
   import survarium.char.CharWindow;
   import survarium.char.SkillBuilds;
   import survarium.constants.Events;
   import survarium.controls.PocketRules;
   import survarium.data.LocalizationData;
   import survarium.interfaces.IPlayerProfile;
   import survarium.player.ProfileSelector;

   public class MessagePlayerInfo extends MessageInfoBase
   {

      // The gap between this window and the player's skills window beside it.
      private static const SKILLS_GAP:Number = 12;

      public var btnAccept:Button;

      public var playerProfile:IPlayerProfile;

      public var profileSelector:ProfileSelector;

      public var textFieldLabel:TextField;

      public var textFieldNickname:TextField;

      // The player's skills (player_gear.md): its skills window, read only, shown beside this one by
      // the Skills button; null when no skills came with its kits (a bot, an older server).
      private var _skills:CharWindow;

      private var _btnSkills:Button;

      // The player's loadouts (player_gear.md, "Loadouts"): a tab each, of the lobby's own kind
      // (SkillBranchTabCh, as the skills window's builds), loadout n at place n, with its build's
      // icon and its number; the one shown selected. A click asks srp for that loadout's kits and
      // build (askLoadout); its answer comes back to this window (showLoadout).
      private static const LOADOUT_ICON:Number = 34;

      private static const LOADOUT_GAP:Number = 8;

      private var _loadoutBar:Sprite;

      // The window's own frame, as configUI left it (without the tabs and the skills window).
      private var _frame:Rectangle;

      // LobbyMenu's ask for loadout n of the player named (lobby::GEAR_LOADOUT).
      public static var askLoadout:Function = null;

      // The window a loadout's answer is for: the newest opened; null when it closed.
      private static var _open:MessagePlayerInfo = null;

      public function MessagePlayerInfo()
      {
         super();
      }

      override protected function configUI() : void
      {
         super.configUI();
         var profileSelectorRendrer:Class = getDefinitionByName("SrvProfileSelector") as Class;
         profileSelector = new profileSelectorRendrer();
         this.profileSelector.local = false;
         (this.playerProfile as MovieClip).addChild(this.profileSelector);
         this.playerProfile.registerInventory(_data.inventoryList);
         this.profileSelector.setupProfiles(_data.profiles);
         this.profileSelector.addEventListener(Events.PROFILE_SELECTED,this.onProfileSelected);
         this.profileSelector.selectProfile(0);
         this.profileSelector.x = 9;
         this.profileSelector.y = 42;
         this.btnAccept.label = LocalizationData.getName("close");
         this.textFieldLabel.text = LocalizationData.getName("player_info_label");
         this.btnAccept.addEventListener(ButtonEvent.CLICK,onMessageAccept,false,0,true);
         this.textFieldNickname.text = _data.nickname;
         this.addSkills();
         this.addLoadouts();
         _open = this;
         addEventListener(Event.REMOVED_FROM_STAGE,this.onGone,false,0,true);
      }

      public static function get open() : MessagePlayerInfo
      {
         return _open;
      }

      public function get nickname() : String
      {
         return _data != null ? String(_data.nickname) : null;
      }

      private function onGone(e:Event) : void
      {
         if(_open == this)
         {
            _open = null;
         }
      }

      // What srp sent with the kits (PlayerSkills): {ranks, shown, loadouts}; null for none.
      private function get view() : Object
      {
         return _data != null ? _data.skills : null;
      }

      private function get shownLoadout() : Object
      {
         var view:Object = this.view;
         if(view == null)
         {
            return null;
         }
         for each(var tab:Object in view.loadouts)
         {
            if(int(tab.loadout) == int(view.shown))
            {
               return tab;
            }
         }
         return null;
      }

      // The tabs, above the window's frame, centred on it: only for two loadouts or more.
      private function addLoadouts() : void
      {
         if(this._loadoutBar != null && this._loadoutBar.parent != null)
         {
            removeChild(this._loadoutBar);
         }
         this._loadoutBar = null;
         var view:Object = this.view;
         if(view == null || view.loadouts == null || view.loadouts.length < 2)
         {
            return;
         }
         var Tab:Class = getDefinitionByName("SkillBranchTabCh") as Class;
         var bar:Sprite = new Sprite();
         bar.name = "loadoutBar";
         // five places across the kit tabs' width (the window's inside)
         var across:Rectangle = this.profileSelector.tabPage.getBounds(this);
         var w:Number = Math.floor(across.width / 5);
         var h:Number = 0;
         for each(var tab:Object in view.loadouts)
         {
            var button:Button = new Tab() as Button;
            button.name = "loadout" + tab.loadout;
            button.data = {
               "name":LocalizationData.getName("st_srp_loadout_title") + " " + tab.loadout,
               "icon":1
            };
            h = button.height;
            button.width = w;
            button.x = (int(tab.loadout) - 1) * w;
            button.selected = int(tab.loadout) == int(view.shown);
            // the branch's icon of the tab's own art gives way to the build's
            if(button.hasOwnProperty("icon") && button["icon"] != null)
            {
               button["icon"].visible = false;
            }
            button.addEventListener(MouseEvent.CLICK,this.onLoadoutClick,false,0,true);
            bar.addChild(button);
            var face:Sprite = new Sprite();
            face.mouseEnabled = false;
            face.mouseChildren = false;
            face.x = button.x;
            var icon:DisplayObject = int(tab.icon) > 0 ? SkillBuilds.skillIcon(int(tab.icon),LOADOUT_ICON) : null;
            if(icon != null)
            {
               icon.x = w / 2;
               icon.y = h / 2;
               icon.alpha = button.selected ? 1 : 0.7;
               face.addChild(icon);
            }
            var number:TextField = this.loadoutNumber(icon != null ? 14 : 22,button.selected);
            number.text = String(tab.loadout);
            number.x = icon != null ? 8 : Math.round((w - number.width) / 2);
            number.y = icon != null ? 4 : Math.round((h - number.height) / 2);
            face.addChild(number);
            bar.addChild(face);
         }
         bar.x = int(across.x + (across.width - 5 * w) / 2);
         bar.y = int(this.frame.top - h - LOADOUT_GAP);
         addChild(bar);
         this._loadoutBar = bar;
      }

      private function get frame() : Rectangle
      {
         if(this._frame == null)
         {
            this._frame = getBounds(this);
         }
         return this._frame;
      }

      private function loadoutNumber(size:int, lit:Boolean) : TextField
      {
         var format:TextFormat = this.textFieldNickname.getTextFormat();
         var field:TextField = new TextField();
         field.defaultTextFormat = new TextFormat(format.font,size,lit ? 16777215 : 9474192,format.bold);
         field.embedFonts = this.textFieldNickname.embedFonts;
         field.selectable = false;
         field.mouseEnabled = false;
         field.autoSize = TextFieldAutoSize.LEFT;
         return field;
      }

      private function onLoadoutClick(e:MouseEvent) : void
      {
         var loadout:int = int(String(DisplayObject(e.currentTarget).name).substr(7));
         var view:Object = this.view;
         if(view == null || loadout == int(view.shown) || askLoadout == null)
         {
            this.addLoadouts();
            return;
         }
         askLoadout(this.nickname,loadout);
         // the shown one stays selected until the answer
         this.addLoadouts();
      }

      // srp's answer to a loadout tab: that loadout's kits (the `93`, as takePlayerInfo makes it) and
      // what came with them (PlayerSkills); the kit tab and the skills window as they were.
      public function showLoadout(profiles:Array, view:Object) : void
      {
         var kit:int = this.profileSelector.selectedProfile;
         this.frame;
         _data.profiles = profiles;
         _data.skills = view;
         this.profileSelector.setupProfiles(profiles);
         this.profileSelector.selectProfile(Math.max(0,Math.min(kit,profiles.length - 1)));
         this.onProfileSelected(null);
         var shown:Boolean = this._skills != null && this._skills.parent == this;
         if(shown)
         {
            removeChild(this._skills);
         }
         var tab:Object = this.shownLoadout;
         var skills:CharWindow = CharWindow.othersWindow(view != null ? view.ranks : null,tab != null ? int(tab.build) : 0,tab != null ? int(tab.icon) : 0);
         if(skills != null)
         {
            skills.addEventListener(Event.CLOSE,this.onSkillsClosed,false,0,true);
         }
         this._skills = skills;
         if(this._btnSkills != null)
         {
            this._btnSkills.visible = skills != null;
         }
         this.addLoadouts();
         if(shown && skills != null)
         {
            this.toggleSkills();
         }
         else
         {
            this.centre();
         }
      }

      private function onProfileSelected(e:Event) : void
      {
         trace("onProfileSelected");
         var kit:Object = this.profileSelector.getSelectedProfileData();
         this.playerProfile.showKitPockets(PocketRules.ofKit(kit));
         this.playerProfile.fillProfileItems(kit);
      }

      // The Skills button, a button of Close's kind left of it, the two centred where Close was, when
      // the player's skills fit this tree.
      private function addSkills() : void
      {
         var view:Object = this.view;
         var tab:Object = this.shownLoadout;
         this._skills = CharWindow.othersWindow(view != null ? view.ranks : null,tab != null ? int(tab.build) : 0,tab != null ? int(tab.icon) : 0);
         if(this._skills == null)
         {
            return;
         }
         this._skills.addEventListener(Event.CLOSE,this.onSkillsClosed,false,0,true);
         this._btnSkills = new (getDefinitionByName(getQualifiedClassName(this.btnAccept)) as Class)();
         this._btnSkills.name = "btnSkills";
         this._btnSkills.label = LocalizationData.getName("st_srp_skills");
         this._btnSkills.width = this.btnAccept.width;
         this._btnSkills.height = this.btnAccept.height;
         var middle:Number = this.btnAccept.x + this.btnAccept.width / 2;
         this._btnSkills.x = int(middle - SKILLS_GAP / 2 - this.btnAccept.width);
         this._btnSkills.y = this.btnAccept.y;
         this.btnAccept.x = int(middle + SKILLS_GAP / 2);
         this._btnSkills.addEventListener(ButtonEvent.CLICK,this.toggleSkills,false,0,true);
         addChildAt(this._btnSkills,getChildIndex(this.btnAccept));
      }

      public function get skillsWindow() : CharWindow
      {
         return this._skills;
      }

      // Shown: beside this window, its top at this one's; the two in the middle of the screen as one.
      private function toggleSkills(e:Event = null) : void
      {
         if(this._skills.parent == this)
         {
            removeChild(this._skills);
         }
         else
         {
            var own:Rectangle = this.frame;
            this._skills.visible = true;
            this._skills.x = own.right + SKILLS_GAP;
            this._skills.y = own.top;
            addChild(this._skills);
         }
         this.centre();
      }

      // Its own close button.
      private function onSkillsClosed(e:Event) : void
      {
         if(this._skills.parent == this)
         {
            removeChild(this._skills);
         }
         this._skills.visible = true;
         this.centre();
      }

      // As Message places a message: the middle of its bounds at the stage's.
      private function centre() : void
      {
         if(stage == null)
         {
            return;
         }
         var bounds:Rectangle = getRect(stage);
         x = int(x + stage.stageWidth / 2 - (bounds.x + bounds.width / 2));
         y = int(y + stage.stageHeight / 2 - (bounds.y + bounds.height / 2));
      }
   }
}
