package survarium.char
{
   import flash.display.MovieClip;
   import flash.events.Event;
   import flash.events.MouseEvent;
   import flash.external.ExternalInterface;
   import flash.text.TextField;
   import flash.utils.Dictionary;
   import scaleform.clik.controls.Button;
   import scaleform.clik.controls.TileList;
   import scaleform.clik.controls.TileListSmoothR;
   import scaleform.clik.data.DataProvider;
   import scaleform.clik.events.ButtonEvent;
   import survarium.buttons.ButtonValue;
   import survarium.controls.FixedText;
   import survarium.controls.Message;
   import survarium.controls.UIWindow;
   import survarium.data.LocalizationData;
   import survarium.data.PropertiesDescriptor;
   
   public class CharWindow extends UIWindow
   {
      
      protected var _data:Object;
      
      protected var _enterName:EnterName;
      
      protected var _treesData:Array = new Array();
      
      protected var _branches:Vector.<PerkBranch> = new Vector.<PerkBranch>();
      
      protected var _branchesDict:Dictionary = new Dictionary();
      
      protected var _reroll_cost:uint = 0;
      
      protected var _perkItems:Array = [];
      
      protected var _charStats:DataProvider;
      
      protected var _startStats:Array = [];
      
      public var points_aviable:int = 0;
      
      public var level_progress_bar:MovieClip;
      
      public var backgrond:MovieClip;
      
      public var _left:MovieClip;
      
      public var _rith:MovieClip;
      
      public var btn_set:Button;
      
      public var btn_reroll:ButtonValue;
      
      public var btn_cancel:Button;
      
      public var avatarList:MovieClip;
      
      public var titulList:MovieClip;
      
      public var avatarIcon:AchiLabel;
      
      public var btn_change_name:Button;
      
      public var btn_change_titul:Button;
      
      public var characteristicsLabel:TextField;
      
      public var characteristicsList:TileList;
      
      public var achievementsLabel:TextField;
      
      public var achievementsList:TileListSmoothR;
      
      public var all_factions:Button;
      
      public var profile_name:FixedText;
      
      public var _klan:TextField;
      
      public var _rpvp:TextField;
      
      public var _rpve:TextField;
      
      public var _max_xp:TextField;
      
      public var _week_pvp:TextField;
      
      public var _week_pve:TextField;
      
      public var _week_xp:TextField;
      
      public var _last_achiv:TextField;
      
      public var _total_achiv:TextField;
      
      public var points_total:TextField;
      
      public var points_total_value:TextField;
      
      public var point_available:TextField;
      
      public var point_available_value:TextField;
      
      public var label:TextField;
      
      protected var _propsDescriptor:PropertiesDescriptor;
      
      public function CharWindow()
      {
         super();
         addEventListener(Event.RENDER,this.init);
      }
      
      public function set reroll_cost(param1:int) : void
      {
         this._reroll_cost = param1;
         this.btn_reroll.value = param1;
      }
      
      public function get reroll_cost() : int
      {
         return this._reroll_cost;
      }
      
      public function init(param1:Event) : void
      {
         var _loc4_:MovieClip = null;
         removeEventListener(Event.RENDER,this.init);
         LocalizationData.addTextField(this.characteristicsLabel,"characteristics_label");
         LocalizationData.addTextField(this.points_total,"points_earned");
         LocalizationData.addTextField(this.point_available,"points_aviable");
         LocalizationData.addTextField(this.label,"abilities");
         LocalizationData.addButton(this.btn_reroll,"reroll");
         LocalizationData.addButton(this.btn_set,"confirm");
         LocalizationData.addButton(this.btn_cancel,"cancel");
         this.btn_set.addEventListener(ButtonEvent.CLICK,this.saveChanges);
         this.btn_reroll.addEventListener(ButtonEvent.CLICK,this.rerollChanges);
         this.btn_cancel.addEventListener(ButtonEvent.CLICK,this.cancelChanges);
         this.btn_reroll.value = this.reroll_cost;
         this.btn_reroll.money_type = 0;
         if(this._rith)
         {
            this._rith.addEventListener(ButtonEvent.CLICK,this.scrollAchiv);
         }
         if(this._left)
         {
            this._left.addEventListener(ButtonEvent.CLICK,this.scrollAchiv);
         }
         if(this.avatarList)
         {
            this.avatarList.btn_set.addEventListener(MouseEvent.CLICK,this.setNewAvatar);
            this.avatarList.btn_cancel.addEventListener(MouseEvent.CLICK,this.hideAvatars);
            this.avatarList.visible = false;
         }
         if(this.titulList)
         {
            this.titulList.visible = false;
            this.titulList.btn_set.addEventListener(MouseEvent.CLICK,this.setNewTitul);
            this.titulList.btn_cancel.addEventListener(MouseEvent.CLICK,this.hideTituls);
         }
         if(this.btn_change_titul)
         {
            this.btn_change_titul.addEventListener(MouseEvent.CLICK,this.showTitulList);
         }
         var _loc2_:Array = [];
         var _loc3_:uint = 0;
         while(_loc3_ < 20)
         {
            _loc4_ = new AchiIcon();
            _loc4_.gotoAndStop(Math.random() * 2);
            _loc2_.push({
               "label":"achievement" + _loc3_.toString(),
               "icon":_loc4_
            });
            _loc3_++;
         }
         this.achievementsList.dataProvider = new DataProvider(_loc2_);
      }
      
      public function setNameChangeAnswer(param1:Boolean, param2:String) : void
      {
         if(this._enterName)
         {
            if(param1)
            {
               MainScene.stage.removeChild(this._enterName);
            }
            else
            {
               this._enterName.textField_error.text = param2;
            }
         }
      }
      
      public function setName(param1:String) : void
      {
         trace("CW:updateNickName setName",param1);
         this.profile_name.text = param1;
      }
      
      public function showTitulList(param1:MouseEvent) : void
      {
         var _loc2_:Array = null;
         var _loc3_:Object = null;
         var _loc4_:int = 0;
         var _loc5_:Object = null;
         if(!this.titulList.visible)
         {
            _loc2_ = new Array();
            _loc3_ = {"name":"нет титула"};
            _loc2_.push(_loc3_);
            _loc4_ = 0;
            while(_loc4_ < 10)
            {
               _loc5_ = {"name":"Титул №" + _loc4_.toString()};
               _loc2_.push(_loc5_);
               _loc4_++;
            }
            param1.stopImmediatePropagation();
            this.titulList.addEventListener(MouseEvent.CLICK,this.onStageClickTitul);
            stage.addEventListener(MouseEvent.CLICK,this.onStageClickTitul);
            this.titulList.visible = true;
            this.titulList.list.dataProvider = new DataProvider(_loc2_);
         }
         else
         {
            this.hideTituls();
         }
      }
      
      public function showEditName(param1:ButtonEvent) : void
      {
         if(!this._enterName)
         {
            this._enterName = new EnterName();
         }
         MainScene.stage.addChild(this._enterName);
         MainScene.layout.reset();
      }
      
      public function apply_char_stats(param1:Array) : void
      {
         var _loc3_:uint = 0;
         trace("CW:apply_char_stats_len:",param1.length);
         var _loc2_:uint = 0;
         while(_loc2_ < param1.length)
         {
            _loc3_ = 0;
            while(_loc3_ < this._startStats.length)
            {
               if(this._startStats[_loc3_].prop_id == param1[_loc2_].prop_id)
               {
                  this._startStats[_loc3_].new_value = param1[_loc2_].prop_value;
               }
               _loc3_++;
            }
            _loc2_++;
         }
         this.characteristicsList.dataProvider = new DataProvider(this._startStats);
      }
      
      protected function resetProps() : void
      {
         var _loc1_:uint = 0;
         while(_loc1_ < this._startStats.length)
         {
            this._startStats[_loc1_].new_value = this._startStats[_loc1_].prop_value;
            _loc1_++;
         }
      }
      
      public function setPropsDescriptor(param1:PropertiesDescriptor) : void
      {
         this._propsDescriptor = param1;
      }
      
      public function setCharacteristics(param1:Array) : void
      {
         var _loc3_:Object = null;
         var _loc4_:Object = null;
         trace("setCharacteristics::",param1 ? param1.length : "null");
         var _loc2_:uint = 0;
         while(_loc2_ < param1.length)
         {
            _loc3_ = param1[_loc2_];
            _loc4_ = this._propsDescriptor.getPropertyDescription(_loc3_.prop_id);
            _loc3_.new_value = _loc3_.prop_value;
            if(_loc4_.direction == 1)
            {
               _loc3_.prefix = _loc3_.prop_value >= 0 ? "+" : "";
            }
            else
            {
               _loc3_.prefix = "-";
            }
            _loc3_.name = _loc4_.prop_name;
            _loc3_.direction = _loc4_.direction;
            if(_loc4_.postfix != undefined)
            {
               _loc3_.postfix = _loc4_.postfix;
            }
            else
            {
               _loc3_.postfix = "";
            }
            _loc2_++;
         }
         this._startStats = param1;
         this.characteristicsList.dataProvider = new DataProvider(this._startStats);
      }
      
      public function setAchievements(param1:Array) : void
      {
         var _loc4_:Object = null;
         var _loc5_:MovieClip = null;
         var _loc2_:Array = new Array();
         var _loc3_:uint = 0;
         while(_loc3_ < param1.length)
         {
            _loc4_ = param1[_loc3_];
            _loc5_ = new AchiIcon();
            _loc5_.gotoAndStop(_loc3_ % 2 + 2);
            _loc2_.push({
               "name":_loc4_.name,
               "icon":_loc5_
            });
            _loc3_++;
         }
         this.achievementsList.dataProvider = new DataProvider(_loc2_);
      }
      
      public function setData(param1:Object) : void
      {
         trace("CW:SetDataCharWindow");
         this._data = param1;
         if(param1.nickname != undefined)
         {
            this.profile_name.text = param1.nickname;
            this.profile_name.visible = false;
         }
         if(param1.trees != undefined)
         {
            trace("CW:updateTress");
            this.points_aviable = param1.points_available;
            this.updatePerkTrees(param1.trees);
         }
         if(param1.points_available != undefined)
         {
            this.setPoints(param1.points_available);
         }
         if(param1.points_unlocked != undefined)
         {
            this.points_total_value.text = param1.points_unlocked;
         }
         if(param1.perks != undefined)
         {
            this.updatePerks(param1.perks);
         }
         if(param1.experience_next_level != 0)
         {
            if(param1.experience_delta != undefined)
            {
               if(param1.experience_delta > param1.experience_current)
               {
                  param1.experience_delta = param1.experience_current;
               }
            }
         }
         this.checkButton();
      }
      
      public function createPerkTree(param1:Object) : void
      {
         this._treesData.push(param1);
         this.createPerkTrees(this._treesData);
      }
      
      public function set_char_stats(param1:Array) : void
      {
         this.setCharacteristics(param1);
      }
      
      protected function updateProps() : void
      {
         var _loc3_:PerkBranch = null;
         var _loc1_:Array = [];
         var _loc2_:uint = 0;
         while(_loc2_ < this._branches.length)
         {
            _loc3_ = this._branches[_loc2_];
            _loc1_.push({
               "id":_loc3_.getData().id,
               "value":_loc3_.selectedIndex
            });
            _loc2_++;
         }
         ExternalInterface.call("on_skills_tree_selection_changed",_loc1_);
      }
      
      protected function onRenderProps(param1:Event) : void
      {
         removeEventListener(Event.RENDER,this.onRenderProps);
         this.updateProps();
      }
      
      protected function onPerkUpdate(param1:Event) : void
      {
         var _loc2_:PerkBranch = param1.target as PerkBranch;
         addEventListener(Event.RENDER,this.onRenderProps);
      }
      
      protected function createStats(param1:Object) : void
      {
         var _loc4_:* = undefined;
         var _loc5_:Object = null;
         var _loc2_:int = int(param1.opened);
         var _loc3_:Array = param1.slots[0].properties;
         if(!_loc3_)
         {
            return;
         }
         for(_loc4_ in _loc3_)
         {
            _loc5_ = _loc3_[_loc4_];
            _loc5_.value = 0;
            _loc5_.new_value = 0;
            this._perkItems.push(_loc5_);
         }
      }
      
      public function createPerkTrees(param1:Array) : void
      {
         var _loc5_:PerkBranch = null;
         var _loc6_:MovieClip = null;
         var _loc2_:int = 300;
         var _loc3_:int = 150;
         var _loc4_:int = 0;
         while(_loc4_ < param1.length)
         {
            if(this._branches.length <= _loc4_ || !this._branches[_loc4_])
            {
               trace("CW:creating new branch!");
               _loc5_ = new SrvPerkBranch();
               _loc5_.addEventListener(Event.CHANGE,this.onPerkUpdate);
               _loc5_.rotation = 90;
               this._branches.push(_loc5_);
               _loc5_.name = "perk_tress_" + String(_loc4_);
               _loc5_.index = _loc4_;
               this._branchesDict[param1[_loc4_].id] = _loc5_;
               _loc6_ = _loc5_.getChildByName("icon") as MovieClip;
               if(_loc6_)
               {
                  _loc6_.gotoAndStop(_loc4_ + 1);
               }
               _loc5_.registerTryUnlock(this.checkPoints);
               _loc5_.setData(param1[_loc4_]);
               this.createStats(param1[_loc4_]);
               addChild(_loc5_);
               _loc5_.unlock(0);
            }
            else
            {
               _loc5_ = this._branches[_loc4_];
            }
            _loc5_.scaleX = 1.6;
            _loc5_.scaleY = 1.6;
            _loc5_.x = 610 + _loc3_ * _loc4_;
            _loc5_.y = 130;
            addChild(_loc5_);
            _loc4_++;
         }
         this._charStats = new DataProvider(this._perkItems);
      }
      
      public function checkButton() : void
      {
         var _loc2_:PerkBranch = null;
         this.btn_set.enabled = false;
         this.btn_cancel.enabled = false;
         var _loc1_:int = 0;
         while(_loc1_ < this._branches.length)
         {
            _loc2_ = this._branches[_loc1_];
            if(_loc2_.anyChanges())
            {
               this.btn_set.enabled = true;
               this.btn_cancel.enabled = true;
               break;
            }
            _loc1_++;
         }
         this.btn_reroll.enabled = false;
         _loc1_ = 0;
         while(_loc1_ < this._branches.length)
         {
            _loc2_ = this._branches[_loc1_];
            if(_loc2_.getData().opened > 0)
            {
               this.btn_reroll.enabled = true;
               break;
            }
            _loc1_++;
         }
      }
      
      override public function closeWindow(param1:Event = null) : void
      {
         super.closeWindow(param1);
         if(this.btn_cancel.enabled)
         {
            this.cancelChanges(null);
         }
      }
      
      protected function showAvatars(param1:MouseEvent) : void
      {
         var _loc2_:Array = null;
         var _loc3_:int = 0;
         var _loc4_:MovieClip = null;
         var _loc5_:Object = null;
         if(!this.avatarList.visible)
         {
            _loc2_ = new Array();
            _loc3_ = 0;
            while(_loc3_ < 10)
            {
               _loc4_ = new MovieClip();
               _loc4_.gotoAndStop(_loc3_ % 2 + 1);
               _loc5_ = {
                  "name":"Нагибатель",
                  "icon":_loc4_
               };
               _loc2_.push(_loc5_);
               _loc3_++;
            }
            param1.stopImmediatePropagation();
            this.avatarList.addEventListener(MouseEvent.CLICK,this.onStageClick);
            stage.addEventListener(MouseEvent.CLICK,this.onStageClick);
            addChild(this.avatarList);
            this.avatarList.visible = true;
            this.avatarList.list.dataProvider = new DataProvider(_loc2_);
         }
         else
         {
            this.hideAvatars();
         }
      }
      
      protected function onStageClick(param1:MouseEvent) : void
      {
         if(!stage)
         {
            return;
         }
         if(stage.focus === this.avatarList)
         {
            return;
         }
         if(param1.currentTarget == this.avatarList)
         {
            param1.stopImmediatePropagation();
         }
         else
         {
            this.hideAvatars();
         }
      }
      
      protected function hideAvatars(param1:MouseEvent = null) : void
      {
         this.avatarList.removeEventListener(MouseEvent.CLICK,this.onStageClick);
         stage.removeEventListener(MouseEvent.CLICK,this.onStageClick);
         this.avatarList.visible = false;
      }
      
      protected function hideTituls(param1:MouseEvent = null) : void
      {
         this.titulList.removeEventListener(MouseEvent.CLICK,this.onStageClickTitul);
         stage.removeEventListener(MouseEvent.CLICK,this.onStageClickTitul);
         this.titulList.visible = false;
      }
      
      protected function setNewTitul(param1:MouseEvent) : void
      {
         var _loc2_:TileListSmoothR = this.titulList.list;
         var _loc3_:* = _loc2_.getRendererAt(_loc2_.selectedIndex,_loc2_.scrollPosition);
         this.hideTituls();
      }
      
      protected function setNewAvatar(param1:MouseEvent) : void
      {
         var _loc2_:TileListSmoothR = this.avatarList.list;
         var _loc3_:* = _loc2_.getRendererAt(_loc2_.selectedIndex,_loc2_.scrollPosition);
         this.hideAvatars();
      }
      
      protected function onStageClickTitul(param1:MouseEvent) : void
      {
         if(!stage)
         {
            return;
         }
         if(stage.focus === this.titulList)
         {
            return;
         }
         if(param1.currentTarget == this.titulList)
         {
            param1.stopImmediatePropagation();
         }
         else
         {
            this.hideTituls();
         }
      }
      
      protected function scrollAchiv(param1:ButtonEvent) : void
      {
         if(param1.target == this._rith)
         {
            if(this.achievementsList.selectedIndex != this.achievementsList.dataProvider.length)
            {
               this.achievementsList.selectedIndex += 1;
            }
         }
         else if(this.achievementsList.selectedIndex != 0)
         {
            --this.achievementsList.selectedIndex;
         }
      }
      
      protected function saveChanges(param1:ButtonEvent) : void
      {
         var _loc5_:PerkBranch = null;
         var _loc6_:Object = null;
         var _loc2_:Array = new Array();
         var _loc3_:Array = new Array();
         var _loc4_:int = 0;
         while(_loc4_ < this._branches.length)
         {
            _loc5_ = this._branches[_loc4_];
            _loc6_ = new Object();
            _loc6_.id = uint(_loc5_.getData().id);
            _loc6_.points = uint(_loc5_.getData().opened);
            _loc2_.push(_loc6_);
            _loc5_.fillPerks(_loc3_);
            _loc4_++;
         }
         ExternalInterface.call("unlock_perks",_loc2_,_loc3_);
      }
      
      protected function rerollChanges(param1:ButtonEvent) : void
      {
         var _loc2_:Object = new Object();
         _loc2_.price = this.reroll_cost;
         _loc2_.text = LocalizationData.getName("message_reroll_text");
         Message.showMessage(1,"reroll",_loc2_,true);
      }
      
      protected function cancelChanges(param1:ButtonEvent) : void
      {
         var _loc3_:PerkBranch = null;
         var _loc2_:int = 0;
         while(_loc2_ < this._branches.length)
         {
            _loc3_ = this._branches[_loc2_];
            _loc3_.reset();
            _loc2_++;
         }
         this.setPoints(this._data.points_available);
         this.btn_set.enabled = false;
         this.btn_cancel.enabled = false;
      }
      
      protected function setPoints(param1:int) : void
      {
         var _loc3_:PerkBranch = null;
         this.point_available_value.text = param1.toString();
         this.points_aviable = param1;
         var _loc2_:int = 0;
         while(_loc2_ < this._branches.length)
         {
            _loc3_ = this._branches[_loc2_];
            _loc3_.reflow();
            _loc2_++;
         }
      }
      
      protected function updatePerks(param1:Array) : void
      {
         var _loc3_:PerkBranch = null;
         this.btn_set.enabled = false;
         this.btn_cancel.enabled = false;
         var _loc2_:int = 0;
         while(_loc2_ < this._branches.length)
         {
            _loc3_ = this._branches[_loc2_];
            _loc3_.selectPerks(param1);
            _loc2_++;
         }
      }
      
      protected function updatePerkTrees(param1:Array) : void
      {
         var _loc4_:PerkBranch = null;
         var _loc2_:int = 0;
         while(_loc2_ < this._branches.length)
         {
            _loc4_ = this._branches[_loc2_];
            _loc4_.unlock(0);
            _loc2_++;
         }
         if(param1.length == 0)
         {
            this.resetProps();
         }
         trace("CW:updatePerkTrees",param1.length);
         var _loc3_:int = 0;
         while(_loc3_ < param1.length)
         {
            _loc4_ = this._branchesDict[param1[_loc3_].id];
            _loc4_.unlock(param1[_loc3_].points);
            _loc3_++;
         }
      }
      
      protected function checkPoints() : void
      {
         var _loc3_:PerkBranch = null;
         var _loc1_:int = 0;
         var _loc2_:int = 0;
         while(_loc2_ < this._branches.length)
         {
            _loc3_ = this._branches[_loc2_];
            _loc1_ += _loc3_.getDiff();
            _loc2_++;
         }
         this.setPoints(this._data.points_available - _loc1_);
      }
   }
}

