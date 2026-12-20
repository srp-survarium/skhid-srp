package survarium.buttons
{
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.events.MouseEvent;
   import flash.text.TextField;
   import flash.geom.Rectangle;
   import survarium.char.SkillIcon069;
   import scaleform.clik.constants.InvalidationType;
   import scaleform.clik.controls.ListItemRenderer;
   import scaleform.gfx.MouseEventEx;
   import survarium.char.SkillProgressIndicator;
   import survarium.constants.Events;
   import survarium.interfaces.ISkillRenderer;
   
   public class SkillListRenderer extends ListItemRenderer implements ISkillRenderer
   {
      
      protected static const LEVELS:Array = ["I","II","III","IV","V","VI"];
      
      public var hoverSprite:Sprite;
      
      public var overSprite:Sprite;
      
      public var background:MovieClip;
      
      public var textFieldLabel:TextField;
      
      public var textFieldLevel:TextField;
      
      public var skillProgressIndicator:SkillProgressIndicator;
      
      public var iconContainer:MovieClip;
      
      public var lockSprite:MovieClip;
      
      public var lockSpriteRed:MovieClip;
      
      protected var _perksIconsContainer:MovieClip;
      private var _skillIcon:SkillIcon069;
      
      protected var _complete:Boolean = false;
      
      protected var _locked:Boolean = false;
      
      private var _unlockable:Boolean = false;
      
      public function SkillListRenderer()
      {
         super();
      }
      
      override public function set enabled(value:Boolean) : void
      {
         super.enabled = value;
         this.lockSprite.visible = enabled == false;
         this.updateDescription();
      }
      
      override public function set data(value:Object) : void
      {
         super.data = value;
         trace("SLR:data",value ? value.enabled : "null");
         if(value && value.enabled != undefined)
         {
            enabled = value.enabled && !this._locked;
         }
         this.updateDescription();
         invalidateData();
      }
      
      public function showLock(show:Boolean) : void
      {
         this.lockSpriteRed.visible = this._locked || show;
      }
      
      public function set unlockable(value:Boolean) : void
      {
         _unlockable = value;
         if(!this._unlockable && this.hoverSprite.visible)
         {
            this.hoverSprite.visible = false;
         }
      }
      
      public function lock(isLocked:Boolean) : void
      {
         _locked = isLocked;
         this.lockSpriteRed.visible = this._locked;
         var dataEnabled:Boolean = true;
         if(_data && _data.enabled != undefined)
         {
            dataEnabled = _data.enabled;
         }
         enabled = dataEnabled && !this._locked;
      }
      
      private function updateDescription() : void
      {
         trace("SLR_updateDescription");
         if(_data)
         {
            _data.description_1 = _data.name;
            if(_data.description_2 is Array)
            {
               _data.description_2_string = _data.description_2[_data.newValue];
            }
            else
            {
               _data.description_2_string = null;
            }
            // Ranks bought with an armour set's skill points (set-skill-points.md): where they count.
            if(int(_data.newSetValue) > 0 && _data.setTip != null)
            {
               _data.description_2_string = (_data.description_2_string != null ? _data.description_2_string + "\n\n" : "") + "<green>" + _data.setTip + "</green>";
            }
         }
         invalidateData();
      }
      
      override protected function handleMouseRollOver(event:MouseEvent) : void
      {
         super.handleMouseRollOver(event);
         this.hoverSprite.visible = enabled && !this._complete && !this._locked && this._unlockable;
         this.overSprite.visible = enabled && !this._locked;
         this.background.gotoAndStop(enabled ? 2 : 1);
         if(_data && _data.antiskills && !this._locked)
         {
            dispatchEvent(new Event(Events.SHOW_ANTISKILLS,true));
         }
      }
      
      override protected function handleMouseRollOut(event:MouseEvent) : void
      {
         super.handleMouseRollOut(event);
         this.hoverSprite.visible = false;
         this.overSprite.visible = false;
         this.background.gotoAndStop(1);
         if(_data && _data.antiskills && !this._locked)
         {
            dispatchEvent(new Event(Events.HIDE_ANTISKILLS,true));
         }
      }
      
      override protected function configUI() : void
      {
         trace("config_slr",this.background,this.hoverSprite);
         super.configUI();
         this.background.gotoAndStop(1);
         preventAutosizing = true;
         this.hoverSprite.visible = false;
         this.overSprite.visible = false;
         this.lockSpriteRed.visible = this._locked;
         this.skillProgressIndicator.registerRenderer(SkillProgressIcon);
         addEventListener(MouseEvent.CLICK,this.onSliderUpdate);
         tooltipRendererName = "SrvPerkTipRenderer";
         mouseChildren = false;
         constraintsDisabled = true;
         _perksIconsContainer = new PerkIconContainer();
         this._perksIconsContainer.gotoAndStop(1);
         this._perksIconsContainer.icons.gotoAndStop(1);
         this.iconContainer.addChildAt(this._perksIconsContainer,this.iconContainer.numChildren - 1);
         _skillIcon = new SkillIcon069();
         _skillIcon.name = "skillIcon069";
         var bounds:Rectangle = _perksIconsContainer.getBounds(iconContainer);
         _skillIcon.x = bounds.x + bounds.width / 2;
         _skillIcon.y = bounds.y + bounds.height / 2;
         _skillIcon.scaleX = _skillIcon.scaleY = Math.min(bounds.width,bounds.height) / 34;
         this.iconContainer.addChildAt(_skillIcon,this.iconContainer.numChildren - 1);
      }
      
      private function onSliderUpdate(event:MouseEventEx) : void
      {
         if((enabled && data && !isInvalid(InvalidationType.DATA)) && !this._locked && !this.lockSpriteRed.visible)
         {
            if(event.buttonIdx == MouseEventEx.LEFT_BUTTON)
            {
               if(!this._complete && this._unlockable)
               {
                  this.skillProgressIndicator.value += 1;
                  _data.newValue = this.skillProgressIndicator.value;
               }
               dispatchEvent(new Event(Events.SKILL_UPDATE,true));
               this.updateDescription();
            }
            else if(_data.newValue > 0)
            {
               // A right click takes a point back, confirmed or not (the owner, 2026-11-27): the
               // window decides (CharWindow.onSkillTakeBack) and calls takeBack when it may.
               dispatchEvent(new Event(Events.SKILL_TAKE_BACK,true));
            }
         }
      }

      // One point fewer, pending until Confirm as a point taken is (Cancel gives it back).
      public function takeBack() : void
      {
         this.skillProgressIndicator.value -= 1;
         _data.newValue = this.skillProgressIndicator.value;
         this.hoverSprite.visible = true;
         dispatchEvent(new Event(Events.SKILL_UPDATE,true));
         this.updateDescription();
      }
      
      override protected function draw() : void
      {
         trace("SLR_RENDRAW::",_data ? _data.tipText : null);
         if(isInvalid(InvalidationType.DATA))
         {
            this.updateData();
         }
         super.draw();
      }
      
      protected function updateData() : void
      {
         var currentValue:uint;
         var maxValue:int;
         mouseChildren = true;
         visible = _data != null;
         if(_data)
         {
            // No row is left with points it no longer reaches: the window refuses a point taken back
            // that would (CharWindow.onSkillTakeBack), where the stock window took that row's points
            // away here unasked (the owner, 2026-11-27: refuse, never cascade).
            currentValue = (_data.newValue);
            this.textFieldLabel.text = _data.name;
            this.textFieldLevel.text = LEVELS[_data.level - 1];
            this.skillProgressIndicator.minimum = 0;
            this.skillProgressIndicator.visible = true;
            maxValue = (_data.maxValue);
            _complete = maxValue == currentValue;
            if(this.hoverSprite.visible && this._complete)
            {
               this.hoverSprite.visible = false;
            }
            trace("slr_update_data",_data.name,_data.enabled,currentValue,maxValue,this._complete);
            this.skillProgressIndicator.maximum = maxValue;
            this.skillProgressIndicator.setRanks = int(_data.newSetValue);
            this.skillProgressIndicator.value = currentValue;
            this.skillProgressIndicator.enabled = enabled;
            this.skillProgressIndicator.invalidateData();
            this.skillProgressIndicator.validateNow();
            this.background.sprite.gotoAndStop(_data.branch + 1);
            _skillIcon.visible = _skillIcon.show(_data.id);
            _perksIconsContainer.visible = !_skillIcon.visible;
            if(!_skillIcon.visible)
            {
               this._perksIconsContainer.gotoAndStop(_data.branch + 1);
               this._perksIconsContainer.icons.gotoAndStop(_data.icon + 1);
            }
            if(enabled)
            {
               this._perksIconsContainer.alpha = currentValue > 0 ? 1 : 0.4;
               this.skillProgressIndicator.alpha = 1;
            }
            else
            {
               this._perksIconsContainer.alpha = 0.6;
               this.skillProgressIndicator.alpha = this._perksIconsContainer.alpha;
            }
            _skillIcon.alpha = _perksIconsContainer.alpha;
         }
      }
   }
}

