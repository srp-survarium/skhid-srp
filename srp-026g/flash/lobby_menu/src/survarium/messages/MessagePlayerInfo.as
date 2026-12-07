package survarium.messages
{
   import flash.display.MovieClip;
   import flash.events.Event;
   import flash.geom.Rectangle;
   import flash.text.TextField;
   import flash.utils.getDefinitionByName;
   import flash.utils.getQualifiedClassName;
   import scaleform.clik.controls.Button;
   import scaleform.clik.events.ButtonEvent;
   import survarium.char.CharWindow;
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
         var skills:Object = _data.skills;
         this._skills = skills != null ? CharWindow.othersWindow(skills.ranks,int(skills.build),int(skills.icon)) : null;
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
            var own:Rectangle = getBounds(this);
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
