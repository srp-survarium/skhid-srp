package survarium.char
{
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import flash.events.Event;
   import scaleform.clik.constants.InvalidationType;
   
   public class BranchSlotPerk extends BranchSlot
   {
      
      protected static const PERKS:uint = 35;
      
      protected var _content:MovieClip;
      
      public var contentCanvas:Sprite;
      
      public var spriteAnchor:MovieClip;
      
      public var main_slot:MovieClip;
      
      public var msk_mc:Sprite;
      
      public var borderline:MovieClip;
      
      public function BranchSlotPerk()
      {
         super();
         if(!this.contentCanvas)
         {
            this.contentCanvas = new Sprite();
            addChild(this.contentCanvas);
         }
      }
      
      public function get content() : MovieClip
      {
         return this._content;
      }
      
      public function set content(param1:MovieClip) : void
      {
         if(param1 != this._content)
         {
            if(this._content)
            {
               if(this.contentCanvas.contains(this._content))
               {
                  this.contentCanvas.removeChild(this._content);
               }
            }
            this._content = param1;
            if(this._content == null)
            {
               return;
            }
            if(this._content != this)
            {
               addChild(this.contentCanvas);
               this._content.x = 0;
               this._content.y = 0;
               this.contentCanvas.addChild(this._content);
               this._content.mouseChildren = false;
            }
         }
      }
      
      override public function get data() : Object
      {
         return _data;
      }
      
      override public function set data(param1:Object) : void
      {
         if(_data == param1)
         {
            return;
         }
         _data = param1;
         invalidate(InvalidationType.DATA);
      }
      
      override public function setMode(param1:uint) : void
      {
         if(textField)
         {
            textField.mouseEnabled = false;
            textField.text = param1.toString();
         }
         if(param1 == LOCK && Boolean(this.data.defData))
         {
            this.data = this.data.defData;
            invalidate(InvalidationType.SETTINGS);
         }
         else if(_mode != param1)
         {
            invalidate(InvalidationType.SETTINGS);
         }
         super.setMode(param1);
      }
      
      public function setData(param1:Object) : void
      {
         this.data = param1;
      }
      
      override public function toString() : String
      {
         return "[BranchSlotPerk " + name + "]";
      }
      
      protected function checkMainSlot() : void
      {
         if(Boolean(this.main_slot) && Boolean(this.data.perks))
         {
            if(this.main_slot.currentFrame != 1)
            {
               _data.icon = null;
               this.main_slot.gotoAndStop(1);
               if(this.main_slot.perk_1_slot)
               {
                  this.main_slot.perk_1_slot.index = index;
                  this.main_slot.perk_1_slot.setData(this.data.perks[0]);
               }
               if(this.main_slot.perk_2_slot)
               {
                  this.main_slot.perk_2_slot.index = index;
                  this.main_slot.perk_2_slot.setData(this.data.perks[1]);
               }
            }
         }
      }
      
      protected function updateMode() : void
      {
         var _loc1_:uint = 0;
         var _loc2_:Boolean = false;
         trace("updateSlotMode",_mode);
         if(_mode == LOCK)
         {
            this.checkMainSlot();
            if(this.data.icon)
            {
               if(this.borderline.currentFrame != 1)
               {
                  this.borderline.gotoAndStop(1);
               }
            }
            else if(this.borderline.currentFrame != 2)
            {
               this.borderline.gotoAndStop(2);
            }
         }
         else if(_mode == AVAILABLE)
         {
            if(this.data.icon)
            {
               if(this.borderline.currentFrame != 1)
               {
                  this.borderline.gotoAndStop(1);
               }
            }
            else
            {
               this.checkMainSlot();
               if(this.borderline.currentFrame != 2)
               {
                  this.borderline.gotoAndStop(2);
               }
            }
         }
         else
         {
            if(Boolean((_mode == UNLOCK || _mode == OPEN) && this.data.dataInit && this.data.dataInit.id != this.data.id) && Boolean(this.main_slot) && this.main_slot.currentFrame != 2)
            {
               this.main_slot.perk_1_slot.content = null;
               this.main_slot.perk_2_slot.content = null;
               this.main_slot.gotoAndStop(2);
            }
            if(this.data.icon)
            {
               _loc1_ = 2 + this.data.color;
               if(this.borderline.currentFrame != _loc1_)
               {
                  this.borderline.gotoAndStop(_loc1_);
               }
            }
            else
            {
               this.checkMainSlot();
               if(this.borderline.currentFrame != 2)
               {
                  this.borderline.gotoAndStop(2);
               }
            }
         }
         if(this.main_slot.currentFrame == 1)
         {
            _loc2_ = _mode != LOCK;
            if(this.main_slot.perk_1_slot.enabled != _loc2_)
            {
               this.main_slot.perk_1_slot.enabled = _loc2_;
               this.main_slot.perk_2_slot.enabled = _loc2_;
            }
         }
         if(Boolean(_mode == LOCK || _mode == AVAILABLE) || Boolean(_mode == OPEN && (this.data.perks && this.data.perks.length > 1 && this.data.dataInit && this.data.dataInit.id == this.data.id)) || Boolean(_mode == UNLOCK) && (Boolean(this.data.dataInit && this.data.dataInit.id == this.data.id)))
         {
            if(this.data.icon)
            {
               this.data.icon.gotoAndStop(this.data.id + PERKS);
            }
            else if(this.data.id == this.data.defData.id)
            {
               _loc1_ = this.main_slot.perk_1_slot.data.id + PERKS;
               if(this.main_slot.perk_1_slot.data.icon.currentFrame != _loc1_)
               {
                  this.main_slot.perk_1_slot.data.icon.gotoAndStop(_loc1_);
               }
               _loc1_ = this.main_slot.perk_2_slot.data.id + PERKS;
               if(this.main_slot.perk_2_slot.data.icon.currentFrame != _loc1_)
               {
                  this.main_slot.perk_2_slot.data.icon.gotoAndStop(_loc1_);
               }
            }
         }
         else if(this.data.icon)
         {
            this.data.icon.gotoAndStop(this.data.id);
         }
         else if(this.data.id == this.data.defData.id)
         {
            _loc1_ = uint(this.main_slot.perk_1_slot.data.id);
            if(this.main_slot.perk_1_slot.data.icon.currentFrame != _loc1_)
            {
               this.main_slot.perk_1_slot.data.icon.gotoAndStop(_loc1_);
            }
            _loc1_ = uint(this.main_slot.perk_2_slot.data.id);
            if(this.main_slot.perk_2_slot.data.icon.currentFrame != _loc1_)
            {
               this.main_slot.perk_2_slot.data.icon.gotoAndStop(_loc1_);
            }
         }
      }
      
      override protected function updateSlot() : void
      {
         trace("updateSlotPerk");
         mouseChildren = true;
         if(_data != null)
         {
            if(_data.icon)
            {
               this.content = _data.icon;
            }
            else
            {
               this.content = null;
            }
            if(this.contentCanvas)
            {
               this.contentCanvas.mouseEnabled = false;
            }
            if(this.content)
            {
               this.content.mouseEnabled = false;
            }
            if(mask)
            {
               this.contentCanvas.x = -1;
               this.contentCanvas.y = 0;
            }
            else
            {
               this.contentCanvas.x = 0;
               this.contentCanvas.y = -6;
            }
            setChildIndex(this.contentCanvas,getChildIndex(getChildByName("spriteAnchor")));
         }
         else
         {
            this.content = null;
         }
      }
      
      public function onRemoved(param1:Event = null) : void
      {
         removeEventListener(Event.REMOVED_FROM_STAGE,this.onRemoved);
         this.content = null;
      }
      
      override protected function configUI() : void
      {
         if(!_data && Boolean(this.main_slot))
         {
            this.main_slot.gotoAndStop("free");
         }
         if(this.borderline)
         {
            this.borderline.mouseEnabled = false;
         }
         super.configUI();
         mouseChildren = true;
         this.contentCanvas.mouseEnabled = false;
         mouseEnabled = true;
         constraintsDisabled = true;
         addEventListener(Event.REMOVED_FROM_STAGE,this.onRemoved,false,0,true);
      }
      
      override protected function draw() : void
      {
         if(isInvalid(InvalidationType.SETTINGS) && _mode != uint.MAX_VALUE)
         {
            this.updateMode();
         }
         super.draw();
      }
   }
}

